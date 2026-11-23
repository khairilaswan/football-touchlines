//! The tuning registry: every gameplay number the Developer Studio can see
//! and change.
//!
//! Numbers are declared where they are used with the [`knobs!`] macro. Each
//! one becomes a small function (`SAVE_BASE()`) that reads its live value, so
//! a change made in the studio applies the next time the game uses it,
//! without a restart. The default is always the number the game shipped
//! with, so an untouched registry plays exactly like the code did before.
//!
//! Values are kept as `f64` bits in atomics: reading one is a single load,
//! cheap enough for the match engine's inner loop.
//!
//! A *tuning set* is a map from key to value holding only the numbers that
//! differ from their defaults. Sets are what presets, mods and the
//! `tuning.json` file store.

use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, OnceLock};

use serde::{Deserialize, Serialize};

pub mod bench;
mod catalogue;
pub mod set;
pub mod view;

pub use catalogue::{group_info, GroupInfo, GROUPS};
pub use set::{compare, Diff, Preset, TuningSet};

/// What sort of number a knob holds, so the studio can show the right input.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Num {
    /// A decimal number (`f32`/`f64` in the code).
    Real,
    /// A whole number (any integer type in the code).
    Whole,
}

/// One tunable number.
pub struct Knob {
    /// Stable id prefix of the block it was declared in (`engine`, `pds.sens`).
    pub prefix: &'static str,
    /// The constant's name in the code (`SAVE_BASE`).
    pub name: &'static str,
    /// For array knobs: which element this is, and its label.
    pub index: Option<(usize, &'static str)>,
    /// Category id (see [`GROUPS`]).
    pub group: &'static str,
    /// Sub-heading inside the category.
    pub section: &'static str,
    /// What the number does, from the doc comment in the code.
    pub doc: &'static str,
    /// Where it is declared, for the "used by" panel.
    pub file: &'static str,
    pub line: u32,
    pub num: Num,
    /// The code type was `f32`: show values at f32 precision.
    pub narrow: bool,
    pub default: f64,
    /// Explicit range from the declaration, if it gave one.
    pub range: Option<(f64, f64)>,
    cell: AtomicU64,
    /// Position in [`all`], set when the index is built (for scoped values).
    slot: AtomicUsize,
}

impl Knob {
    #[allow(clippy::too_many_arguments)]
    pub const fn new(
        prefix: &'static str,
        name: &'static str,
        index: Option<(usize, &'static str)>,
        group: &'static str,
        section: &'static str,
        doc: &'static str,
        file: &'static str,
        line: u32,
        num: Num,
        narrow: bool,
        default: f64,
        range: Option<(f64, f64)>,
    ) -> Knob {
        Knob {
            prefix,
            name,
            index,
            group,
            section,
            doc,
            file,
            line,
            num,
            narrow,
            default,
            range,
            cell: AtomicU64::new(default.to_bits()),
            slot: AtomicUsize::new(usize::MAX),
        }
    }

    /// The live value (or this thread's scoped value, see [`with_values`]).
    #[inline]
    pub fn get(&self) -> f64 {
        if SCOPES.load(Ordering::Relaxed) > 0 {
            if let Some(v) = self.scoped() {
                return v;
            }
        }
        f64::from_bits(self.cell.load(Ordering::Relaxed))
    }

    #[cold]
    fn scoped(&self) -> Option<f64> {
        let slot = self.slot.load(Ordering::Relaxed);
        SCOPE.with(|s| s.borrow().as_ref().and_then(|v| v.0.get(slot).copied()))
    }

    /// The live value, ignoring any scope.
    pub fn live(&self) -> f64 {
        f64::from_bits(self.cell.load(Ordering::Relaxed))
    }

    /// Sets the live value, clamped to the knob's range and rounded for
    /// whole numbers. Returns what was stored.
    pub fn put(&self, v: f64) -> f64 {
        let (lo, hi) = self.bounds();
        let mut v = if v.is_finite() { v.clamp(lo, hi) } else { self.default };
        if self.num == Num::Whole {
            v = v.round();
        }
        self.cell.store(v.to_bits(), Ordering::Relaxed);
        v
    }

    pub fn reset(&self) {
        self.cell.store(self.default.to_bits(), Ordering::Relaxed);
    }

    pub fn changed(&self) -> bool {
        self.live().to_bits() != self.default.to_bits()
    }

    /// The stable key presets and tuning files use (`engine.save_base`,
    /// `players.tier_ability.2`).
    pub fn key(&self) -> String {
        let mut k = format!("{}.{}", self.prefix, self.name.to_ascii_lowercase());
        if let Some((i, _)) = self.index {
            k.push_str(&format!(".{}", i + 1));
        }
        k
    }

    /// The range the studio allows. An explicit range wins; otherwise one is
    /// worked out from the default so silly values are not possible but
    /// there is plenty of room to experiment.
    pub fn bounds(&self) -> (f64, f64) {
        if let Some(r) = self.range {
            return r;
        }
        auto_range(self.default, self.num)
    }

    /// A value rounded for display (f32 knobs show as the code wrote them).
    pub fn show(&self, v: f64) -> f64 {
        tidy(v, self.narrow)
    }
}

/// Rounds away float noise: `0.3f32 as f64` shows as 0.3.
pub fn tidy(v: f64, narrow: bool) -> f64 {
    if narrow {
        format!("{}", v as f32).parse().unwrap_or(v)
    } else {
        v
    }
}

/// A sensible range for a number with no declared range.
pub fn auto_range(d: f64, num: Num) -> (f64, f64) {
    let whole = num == Num::Whole;
    if d == 0.0 {
        return if whole { (-10.0, 100.0) } else { (-1.0, 1.0) };
    }
    if d < 0.0 {
        let (_, hi) = auto_range(-d, num);
        return (-hi, hi);
    }
    if whole {
        // Counts, days, thresholds: from 0 to well above the default.
        let hi = (d * 4.0).max(d + 10.0);
        return (0.0, hi.round());
    }
    if d <= 1.0 {
        // Chances, shares and small multipliers.
        return (0.0, (d * 4.0).max(1.0));
    }
    (0.0, d * 4.0)
}

/// A block of knobs declared together (one `knobs!` invocation): one slice
/// per constant (arrays have one knob per element).
pub type Block = &'static [&'static [Knob]];

static INDEX: OnceLock<(Vec<&'static Knob>, HashMap<String, usize>)> = OnceLock::new();

fn index() -> &'static (Vec<&'static Knob>, HashMap<String, usize>) {
    INDEX.get_or_init(|| {
        let all: Vec<&'static Knob> = catalogue::BLOCKS.iter().flat_map(|b| b.iter().flat_map(|k| k.iter())).collect();
        let mut keys = HashMap::new();
        for (i, k) in all.iter().enumerate() {
            k.slot.store(i, Ordering::Relaxed);
            let prev = keys.insert(k.key(), i);
            debug_assert!(prev.is_none(), "duplicate tuning key {}", k.key());
        }
        (all, keys)
    })
}

/// How many `knobs!` blocks the catalogue lists (a test checks it against the source).
pub fn block_count() -> usize {
    catalogue::BLOCKS.len()
}

/// Every knob, in catalogue order.
pub fn all() -> &'static [&'static Knob] {
    &index().0
}

/// The knob with this key.
pub fn knob(key: &str) -> Option<&'static Knob> {
    let (all, keys) = index();
    keys.get(key).map(|&i| all[i])
}

/// Sets one value. Returns the value stored (clamped), or None for an unknown key.
pub fn set(key: &str, v: f64) -> Option<f64> {
    knob(key).map(|k| k.put(v))
}

/// Puts every knob back to its default.
pub fn reset_all() {
    for k in all() {
        k.reset();
    }
}

/// The numbers that differ from their defaults.
pub fn current() -> TuningSet {
    let mut values = BTreeMap::new();
    for k in all() {
        if k.changed() {
            values.insert(k.key(), k.show(k.live()));
        }
    }
    TuningSet { values }
}

/// Resets everything, then applies a set. Returns the keys it did not know
/// (from an older or newer version, or a typo in a mod file).
pub fn apply(tuning: &TuningSet) -> Vec<String> {
    reset_all();
    let mut unknown = Vec::new();
    for (key, v) in &tuning.values {
        if set(key, *v).is_none() {
            unknown.push(key.clone());
        }
    }
    unknown
}

// ------------------------------------------------------------ scoped values

/// A full set of values, one per knob, that a thread can play with instead
/// of the live ones (the test bench compares two sets side by side without
/// touching the game's own numbers).
#[derive(Clone)]
pub struct Values(Arc<Vec<f64>>);

impl Values {
    /// The shipped defaults.
    pub fn defaults() -> Values {
        Values(Arc::new(all().iter().map(|k| k.default).collect()))
    }

    /// The numbers the game is using now.
    pub fn live() -> Values {
        Values(Arc::new(all().iter().map(|k| k.live()).collect()))
    }

    /// The defaults with a set on top (values clamped like the studio does).
    pub fn of(set: &TuningSet) -> Values {
        let (clean, _) = set.cleaned();
        Values(Arc::new(all().iter().map(|k| clean.values.get(&k.key()).copied().unwrap_or(k.default)).collect()))
    }
}

static SCOPES: AtomicUsize = AtomicUsize::new(0);

thread_local! {
    static SCOPE: RefCell<Option<Values>> = const { RefCell::new(None) };
}

/// The values this thread is playing with, if it is inside `with_values`
/// (worker threads take them along so parallel work sees the same numbers).
pub fn scoped() -> Option<Values> {
    if SCOPES.load(Ordering::Relaxed) == 0 {
        return None;
    }
    SCOPE.with(|s| s.borrow().clone())
}

/// Runs `f` on this thread with `values` instead of the live numbers.
pub fn with_values<T>(values: &Values, f: impl FnOnce() -> T) -> T {
    struct Guard(Option<Values>);
    impl Drop for Guard {
        fn drop(&mut self) {
            let prev = self.0.take();
            SCOPE.with(|s| *s.borrow_mut() = prev);
            SCOPES.fetch_sub(1, Ordering::Relaxed);
        }
    }
    let _ = all();
    SCOPES.fetch_add(1, Ordering::Relaxed);
    let prev = SCOPE.with(|s| s.borrow_mut().replace(values.clone()));
    let _guard = Guard(prev);
    f()
}

/// Turns a stored number into the type the code uses.
pub trait FromKnob {
    fn from_knob(v: f64) -> Self;
}

macro_rules! from_knob {
    ($($t:ty),*) => {
        $(impl FromKnob for $t {
            #[inline]
            fn from_knob(v: f64) -> Self {
                v as $t
            }
        })*
    };
}
from_knob!(f32, f64, i8, i16, i32, i64, u8, u16, u32, u64, usize);

/// Whether a code type is a whole number.
pub trait KnobType {
    const NUM: Num;
    const NARROW: bool = false;
}
macro_rules! knob_type {
    ($num:ident: $($t:ty),*) => { $(impl KnobType for $t { const NUM: Num = Num::$num; })* };
}
knob_type!(Whole: i8, i16, i32, i64, u8, u16, u32, u64, usize);
impl KnobType for f64 {
    const NUM: Num = Num::Real;
}
impl KnobType for f32 {
    const NUM: Num = Num::Real;
    const NARROW: bool = true;
}

/// Declares tunable numbers.
///
/// ```ignore
/// knobs! {
///     ENGINE in "engine", group "match", section "Shooting";
///     /// How keen players are to shoot.
///     pub SHOT_WILLINGNESS: f32 = 1.0;
///     /// Explicit range.
///     pub SAVE_BASE: f32 = 0.3 => [0.0, 1.0];
///     /// One knob per element; labels are optional.
///     pub WORDS_A_DAY: [u8; 3] = [2, 6, 12] => labels ["Low", "Normal", "High"];
/// }
/// ```
///
/// Each item becomes a function with the constant's name returning its live
/// value (`SHOT_WILLINGNESS()`), so the code reads it every time it is used.
/// `ENGINE` becomes a module holding the knobs and `ENGINE::ALL`, which must
/// be listed in `tuning/catalogue.rs`.
#[macro_export]
macro_rules! knobs {
    (
        $block:ident in $prefix:literal, group $group:literal, section $section:literal;
        $($items:tt)*
    ) => {
        $crate::knobs!(@munch [$block $prefix $group $section] [] [] $($items)*);
    };

    // Array with labels.
    (@munch $hdr:tt [$($defs:tt)*] [$($list:tt)*]
        $(#[doc = $doc:literal])* $vis:vis $name:ident : [$ty:ty; $n:literal] = [$($val:expr),* $(,)?] => labels [$($lab:literal),* $(,)?] ; $($rest:tt)*
    ) => {
        $crate::knobs!(@munch $hdr
            [$($defs)* (many $vis $name ($ty) $n [$($val),*] [$($lab),*] [$($doc),*])]
            [$($list)* $name]
            $($rest)*);
    };
    // Array.
    (@munch $hdr:tt [$($defs:tt)*] [$($list:tt)*]
        $(#[doc = $doc:literal])* $vis:vis $name:ident : [$ty:ty; $n:literal] = [$($val:expr),* $(,)?] ; $($rest:tt)*
    ) => {
        $crate::knobs!(@munch $hdr
            [$($defs)* (many $vis $name ($ty) $n [$($val),*] [] [$($doc),*])]
            [$($list)* $name]
            $($rest)*);
    };
    // Pair.
    (@munch $hdr:tt [$($defs:tt)*] [$($list:tt)*]
        $(#[doc = $doc:literal])* $vis:vis $name:ident : ($t1:ty, $t2:ty) = ($a:expr, $b:expr) ; $($rest:tt)*
    ) => {
        $crate::knobs!(@munch $hdr
            [$($defs)* (pair $vis $name ($t1) ($t2) ($a) ($b) [$($doc),*])]
            [$($list)* $name]
            $($rest)*);
    };
    // Scalar with explicit range.
    (@munch $hdr:tt [$($defs:tt)*] [$($list:tt)*]
        $(#[doc = $doc:literal])* $vis:vis $name:ident : $ty:ty = $val:expr => [$lo:expr, $hi:expr] ; $($rest:tt)*
    ) => {
        $crate::knobs!(@munch $hdr
            [$($defs)* (one $vis $name ($ty) ($val) (Some(($lo as f64, $hi as f64))) [$($doc),*])]
            [$($list)* $name]
            $($rest)*);
    };
    // Scalar.
    (@munch $hdr:tt [$($defs:tt)*] [$($list:tt)*]
        $(#[doc = $doc:literal])* $vis:vis $name:ident : $ty:ty = $val:expr ; $($rest:tt)*
    ) => {
        $crate::knobs!(@munch $hdr
            [$($defs)* (one $vis $name ($ty) ($val) (None) [$($doc),*])]
            [$($list)* $name]
            $($rest)*);
    };
    // Done: emit.
    (@munch [$block:ident $prefix:literal $group:literal $section:literal] [$($defs:tt)*] [$($list:ident)*]) => {
        #[allow(non_snake_case, non_upper_case_globals, dead_code, unused_imports)]
        pub mod $block {
            use super::*;
            $( $crate::knobs!(@static $prefix $group $section $defs); )*
            pub static ALL: &[&[$crate::tuning::Knob]] = &[ $( &$list ),* ];
        }
        $( $crate::knobs!(@fn $block $defs); )*
    };

    (@static $prefix:literal $group:literal $section:literal (one $vis:vis $name:ident ($ty:ty) ($val:expr) ($range:expr) [$($doc:literal),*])) => {
        pub static $name: [$crate::tuning::Knob; 1] = [$crate::tuning::Knob::new(
            $prefix, stringify!($name), None, $group, $section,
            concat!($($doc, "\n"),*), file!(), line!(),
            <$ty as $crate::tuning::KnobType>::NUM, <$ty as $crate::tuning::KnobType>::NARROW,
            ($val) as f64, $range,
        )];
    };
    (@static $prefix:literal $group:literal $section:literal (many $vis:vis $name:ident ($ty:ty) $n:literal [$($val:expr),*] [$($lab:literal),*] [$($doc:literal),*])) => {
        pub static $name: [$crate::tuning::Knob; $n] = {
            const VALS: [f64; $n] = [$(($val) as f64),*];
            const LABS: &[&str] = &[$($lab),*];
            let mut out: [::std::mem::MaybeUninit<$crate::tuning::Knob>; $n] = [const { ::std::mem::MaybeUninit::uninit() }; $n];
            let mut i = 0;
            while i < $n {
                let lab = if i < LABS.len() { LABS[i] } else { "" };
                out[i] = ::std::mem::MaybeUninit::new($crate::tuning::Knob::new(
                    $prefix, stringify!($name), Some((i, lab)), $group, $section,
                    concat!($($doc, "\n"),*), file!(), line!(),
                    <$ty as $crate::tuning::KnobType>::NUM, <$ty as $crate::tuning::KnobType>::NARROW,
                    VALS[i], None,
                ));
                i += 1;
            }
            // SAFETY: every element was written in the loop above.
            unsafe { ::std::mem::transmute::<_, [$crate::tuning::Knob; $n]>(out) }
        };
    };

    (@static $prefix:literal $group:literal $section:literal (pair $vis:vis $name:ident ($t1:ty) ($t2:ty) ($a:expr) ($b:expr) [$($doc:literal),*])) => {
        pub static $name: [$crate::tuning::Knob; 2] = [
            $crate::tuning::Knob::new(
                $prefix, stringify!($name), Some((0, "")), $group, $section,
                concat!($($doc, "\n"),*), file!(), line!(),
                <$t1 as $crate::tuning::KnobType>::NUM, <$t1 as $crate::tuning::KnobType>::NARROW,
                ($a) as f64, None,
            ),
            $crate::tuning::Knob::new(
                $prefix, stringify!($name), Some((1, "")), $group, $section,
                concat!($($doc, "\n"),*), file!(), line!(),
                <$t2 as $crate::tuning::KnobType>::NUM, <$t2 as $crate::tuning::KnobType>::NARROW,
                ($b) as f64, None,
            ),
        ];
    };
    (@fn $block:ident (pair $vis:vis $name:ident ($t1:ty) ($t2:ty) ($a:expr) ($b:expr) [$($doc:literal),*])) => {
        $(#[doc = $doc])*
        #[allow(non_snake_case)]
        #[inline]
        $vis fn $name() -> ($t1, $t2) {
            (
                <$t1 as $crate::tuning::FromKnob>::from_knob($block::$name[0].get()),
                <$t2 as $crate::tuning::FromKnob>::from_knob($block::$name[1].get()),
            )
        }
    };
    (@fn $block:ident (one $vis:vis $name:ident ($ty:ty) ($val:expr) ($range:expr) [$($doc:literal),*])) => {
        $(#[doc = $doc])*
        #[allow(non_snake_case)]
        #[inline]
        $vis fn $name() -> $ty {
            <$ty as $crate::tuning::FromKnob>::from_knob($block::$name[0].get())
        }
    };
    (@fn $block:ident (many $vis:vis $name:ident ($ty:ty) $n:literal [$($val:expr),*] [$($lab:literal),*] [$($doc:literal),*])) => {
        $(#[doc = $doc])*
        #[allow(non_snake_case)]
        #[inline]
        $vis fn $name() -> [$ty; $n] {
            ::std::array::from_fn(|i| <$ty as $crate::tuning::FromKnob>::from_knob($block::$name[i].get()))
        }
    };
}
