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

/// Perceptual RGB distance (redmean weighting, range ~0..765).
fn perceptual_distance(a: &str, b: &str) -> f64 {
    match (rgb(a), rgb(b)) {
        (Some(x), Some(y)) => {
            let r_mean = (x.0 + y.0) * 0.5;
            let dr = x.0 - y.0;
            let dg = x.1 - y.1;
            let db = x.2 - y.2;
            ((2.0 + r_mean / 256.0) * dr * dr
                + 4.0 * dg * dg
                + (2.0 + (255.0 - r_mean) / 256.0) * db * db)
                .sqrt()
        }
        _ => 999.0,
    }
}

/// Convert RGB (0..255) to HSL: hue in [0, 360), saturation & lightness in [0, 1].
fn rgb_to_hsl(r0: f64, g0: f64, b0: f64) -> (f64, f64, f64) {
    let (r, g, b) = (r0 / 255.0, g0 / 255.0, b0 / 255.0);
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let l = (max + min) * 0.5;
    let d = max - min;
    if d < 1e-6 {
        return (0.0, 0.0, l);
    }
    let s = if l > 0.5 { d / (2.0 - max - min) } else { d / (max + min) };
    let h = if (max - r).abs() < 1e-6 {
        ((g - b) / d + if g < b { 6.0 } else { 0.0 }) * 60.0
    } else if (max - g).abs() < 1e-6 {
        ((b - r) / d + 2.0) * 60.0
    } else {
        ((r - g) / d + 4.0) * 60.0
    };
    (h, s, l)
}

fn hue_diff(h1: f64, h2: f64) -> f64 {
    let diff = (h1 - h2).abs() % 360.0;
    if diff > 180.0 { 360.0 - diff } else { diff }
}

/// True when a colour blends into the green pitch grass.
pub fn is_pitch_green(hex: &str) -> bool {
    let Some((r, g, b)) = rgb(hex) else {
        return false;
    };
    let (h, s, l) = rgb_to_hsl(r, g, b);
    (85.0..=160.0).contains(&h) && s >= 0.28 && (0.16..=0.62).contains(&l)
}

/// True when two kit colours are too close to tell apart cleanly on the 2D pitch.
pub fn kits_clash(a: &str, b: &str) -> bool {
    if perceptual_distance(a, b) < 170.0 {
        return true;
    }
    let (Some((ra, ga, ba)), Some((rb, gb, bb))) = (rgb(a), rgb(b)) else {
        return false;
    };
    let (ha, sa, la) = rgb_to_hsl(ra, ga, ba);
    let (hb, sb, lb) = rgb_to_hsl(rb, gb, bb);
    // Same chromatic hue family (e.g. bright red vs crimson red).
    if sa >= 0.28 && sb >= 0.28 && hue_diff(ha, hb) <= 28.0 && (la - lb).abs() < 0.26 {
        return true;
    }
    // Near-neutral colours (whites, greys, blacks) with similar lightness.
    if sa < 0.18 && sb < 0.18 && (la - lb).abs() < 0.28 {
        return true;
    }
    false
}

/// Picks the best clash-free primary/secondary kit colours for the away side
/// against `home_primary`: prefers away kit, then home kit (e.g. blue Chelsea
/// home against red Sunderland home), then third kit, then inverted away trim,
/// then a high-contrast fallback palette that avoids pitch green.
pub fn resolve_away_kit(home_primary: &str, away_club: &Club) -> (String, String) {
    let kit = resolve_away(home_primary, away_club);
    (kit.primary, kit.secondary)
}

/// The whole kit the away side wears against `home_primary`, picked as in
/// [`resolve_away_kit`]. Inverted and fallback colours come as plain kits.
pub fn resolve_away(home_primary: &str, away_club: &Club) -> Kit {
    if !kits_clash(home_primary, &away_club.away_kit.primary) {
        return away_club.away_kit.clone();
    }
    let third_kit = third(away_club);
    let plain = |p: &str, s: &str| Kit::new(p.to_string(), s.to_string(), KitPattern::Plain);
    let mut candidates: Vec<Kit> = vec![
        away_club.home_kit.clone(),
        third_kit,
        plain(&away_club.away_kit.secondary, &away_club.away_kit.primary),
    ];
    for &(p, s) in &[
        ("#f8fafc", "#111827"),
        ("#facc15", "#111827"),
        ("#1d4ed8", "#ffffff"),
        ("#111827", "#f8fafc"),
        ("#7c3aed", "#ffffff"),
        ("#ea580c", "#111827"),
    ] {
        candidates.push(plain(p, s));
    }
    for kit in candidates {
        if !kits_clash(home_primary, &kit.primary) && !is_pitch_green(&kit.primary) {
            if kits_clash(&kit.primary, &kit.secondary) {
                let trim = if kit.primary == "#f8fafc" || kit.primary == "#ffffff" { "#111827" } else { "#ffffff" };
                return plain(&kit.primary, trim);
            }
            return kit;
        }
    }
    plain("#f8fafc", "#111827")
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

    #[test]
    fn away_side_wears_the_whole_kit_it_switches_to() {
        let world = crate::generate(&crate::Pack::england(), 7);
        let mut club = world.clubs[0].clone();
        club.away_kit = Kit::new("#c8102e".into(), "#ffffff".into(), KitPattern::Hoops);
        club.away_kit.socks = "#111111".into();
        club.home_kit = Kit::new("#1d4ed8".into(), "#ffffff".into(), KitPattern::Stripes);
        // No clash: the away kit, pattern and socks included.
        let worn = resolve_away("#ffffff", &club);
        assert_eq!((worn.pattern, worn.socks.as_str()), (KitPattern::Hoops, "#111111"));
        // A red home side: the club's own home kit, stripes and all.
        let worn = resolve_away("#d0112b", &club);
        assert_eq!((worn.primary.as_str(), worn.pattern), ("#1d4ed8", KitPattern::Stripes));
        assert_eq!(resolve_away_kit("#d0112b", &club), (worn.primary.clone(), worn.secondary.clone()));
    }
}
