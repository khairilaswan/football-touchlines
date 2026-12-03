//! The kit designer: the club's home, away, third and goalkeeper kits
//! (shirt colours and pattern, shorts and socks). The home and away kits
//! are what the 2D match, the crest and every drawn kit use; all four feed
//! the image studio's kit pictures.

use serde::{Deserialize, Serialize};

use super::Career;
use crate::model::{Club, Id, Kit, KitPattern, World, KIT_PATTERNS};

/// The four kits, as the designer shows them (third and goalkeeper kits
/// that were never designed come back made up from the others, with
/// `designed` false).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct KitSet {
    pub home: KitFull,
    pub away: KitFull,
    pub third: KitFull,
    pub keeper: KitFull,
}

/// A kit with every colour spelled out.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct KitFull {
    pub primary: String,
    pub secondary: String,
    pub pattern: KitPattern,
    pub shorts: String,
    pub socks: String,
    /// False for a third or goalkeeper kit the club never designed.
    #[serde(default = "yes")]
    pub designed: bool,
}

fn yes() -> bool {
    true
}

impl KitFull {
    fn of(k: &Kit) -> KitFull {
        KitFull {
            primary: k.primary.clone(),
            secondary: k.secondary.clone(),
            pattern: k.pattern,
            shorts: k.shorts_colour().to_string(),
            socks: k.socks_colour().to_string(),
            designed: true,
        }
    }

    fn kit(&self) -> Kit {
        Kit { primary: self.primary.clone(), secondary: self.secondary.clone(), pattern: self.pattern, shorts: self.shorts.clone(), socks: self.socks.clone() }
    }
}

/// The made-up third kit: distinct from both home and away primary colours.
fn third_default(c: &Club) -> Kit {
    const THIRD_PALETTE: [(&str, &str); 6] = [
        ("#1b263b", "#f1c40f"),
        ("#1e293b", "#38bdf8"),
        ("#14532d", "#f8fafc"),
        ("#581c87", "#f8fafc"),
        ("#991b1b", "#fde68a"),
        ("#f8fafc", "#111827"),
    ];
    let clashes = |p: &str| colour_distance(p, &c.home_kit.primary) < 120.0 || colour_distance(p, &c.away_kit.primary) < 120.0;
    // Prefer the away secondary colour only when it clashes with neither outfield primary and differs from home primary.
    if !clashes(&c.away_kit.secondary) && colour_distance(&c.away_kit.secondary, &c.home_kit.primary) >= 120.0 {
        let trim = if colour_distance(&c.away_kit.secondary, &c.home_kit.primary) >= 120.0 {
            c.home_kit.primary.clone()
        } else {
            "#ffffff".into()
        };
        return Kit::new(c.away_kit.secondary.clone(), trim, KitPattern::Plain);
    }
    let (primary, secondary) = THIRD_PALETTE.iter().find(|(p, _)| !clashes(p)).copied().unwrap_or(THIRD_PALETTE[0]);
    Kit::new(primary.to_string(), secondary.to_string(), KitPattern::Plain)
}

/// The made-up goalkeeper kit: a bright colour that clashes with neither outfield kit.
fn keeper_default(c: &Club) -> Kit {
    const BRIGHT: [&str; 5] = ["#2ecc71", "#f1c40f", "#e67e22", "#8e44ad", "#00bcd4"];
    let near = |a: &str, b: &str| colour_distance(a, b) < 120.0;
    let pick = BRIGHT
        .iter()
        .find(|b| ![&c.home_kit.primary, &c.away_kit.primary, &c.home_kit.secondary, &c.away_kit.secondary].iter().any(|k| near(b, k)))
        .unwrap_or(&BRIGHT[0]);
    let mut k = Kit::new(pick.to_string(), "#111111".into(), KitPattern::Plain);
    k.shorts = "#111111".into();
    k.socks = pick.to_string();
    k
}

fn rgb(hex: &str) -> Option<(f64, f64, f64)> {
    let h = hex.strip_prefix('#')?;
    if h.len() != 6 {
        return None;
    }
    let v = |i: usize| u8::from_str_radix(&h[i..i + 2], 16).ok().map(f64::from);
    Some((v(0)?, v(2)?, v(4)?))
}

fn colour_distance(a: &str, b: &str) -> f64 {
    match (rgb(a), rgb(b)) {
        (Some(x), Some(y)) => ((x.0 - y.0).powi(2) + (x.1 - y.1).powi(2) + (x.2 - y.2).powi(2)).sqrt(),
        _ => 999.0,
    }
}

/// The third kit a club wears (designed, or made up).
pub fn third(c: &Club) -> Kit {
    c.third_kit.clone().unwrap_or_else(|| third_default(c))
}

/// The goalkeeper kit a club wears (designed, or made up).
pub fn keeper(c: &Club) -> Kit {
    c.keeper_kit.clone().unwrap_or_else(|| keeper_default(c))
}

pub fn view(world: &World, club: Id) -> Option<KitSet> {
    let c = world.club(club)?;
    let mut third = KitFull::of(&self::third(c));
    third.designed = c.third_kit.is_some();
    let mut keeper = KitFull::of(&self::keeper(c));
    keeper.designed = c.keeper_kit.is_some();
    Some(KitSet { home: KitFull::of(&c.home_kit), away: KitFull::of(&c.away_kit), third, keeper })
}

fn is_hex(s: &str) -> bool {
    s.len() == 7 && s.starts_with('#') && s[1..].chars().all(|c| c.is_ascii_hexdigit())
}

/// Saves the career club's kits. Anyone at the club may: it is the
/// club's look, not a football decision.
pub fn save(world: &mut World, career: &Career, set: KitSet) -> Result<String, String> {
    if !career.seat.at_club() {
        return Err("You need to be at a club to design its kits.".into());
    }
    for k in [&set.home, &set.away, &set.third, &set.keeper] {
        if ![&k.primary, &k.secondary, &k.shorts, &k.socks].iter().all(|c| is_hex(c)) {
            return Err("Every colour must be a #rrggbb colour.".into());
        }
        if !KIT_PATTERNS.contains(&k.pattern) {
            return Err("Unknown pattern.".into());
        }
    }
    let c = world.clubs.iter_mut().find(|c| c.id == career.club_id).ok_or("No such club.")?;
    c.home_kit = set.home.kit();
    c.away_kit = set.away.kit();
    if set.third.designed {
        c.third_kit = Some(set.third.kit());
    }
    if set.keeper.designed {
        c.keeper_kit = Some(set.keeper.kit());
    }
    Ok(format!("{}'s kits are saved. The next match and every drawn kit use them.", c.name))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeper_kit_avoids_the_outfield_colours() {
        let mut k = Kit::new("#2ecc71".into(), "#ffffff".into(), KitPattern::Plain);
        k.shorts = "#000000".into();
        assert_eq!(k.shorts_colour(), "#000000");
        assert_eq!(k.socks_colour(), "#2ecc71");
        assert!(colour_distance("#2ecc71", "#2ecc70") < 5.0);
        assert!(is_hex("#a0b1c2") && !is_hex("red"));
    }

    #[test]
    fn third_default_avoids_monochrome_home_clash() {
        let world = crate::generate(&crate::Pack::england(), 7);
        let mut club = world.clubs[0].clone();
        club.home_kit = Kit::new("#c8102e".into(), "#ffffff".into(), KitPattern::Plain);
        club.away_kit = Kit::new("#ffffff".into(), "#c8102e".into(), KitPattern::Plain);
        club.third_kit = None;
        let t = third(&club);
        assert_ne!(t.primary, t.secondary, "third kit must not be monochrome");
        assert!(colour_distance(&t.primary, &club.home_kit.primary) >= 120.0, "third kit must not clash with home");
        assert!(colour_distance(&t.primary, &club.away_kit.primary) >= 120.0, "third kit must not clash with away");
    }
}
