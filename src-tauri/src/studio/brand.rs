//! The club's brand on its pictures. Kits are drawn by the game itself, flat
//! and front on, in the kit editor's colours and design, with the real
//! crest and the sponsors' logos pasted where they belong (crest on the
//! wearer's left chest or in the middle, the kit maker on the right, the shirt
//! sponsor where the designer put it, the sleeve sponsor on the left sleeve). An engine that takes
//! reference pictures then only turns that drawing into a photo, so the
//! logos stay exactly as they are; without one the drawing is the picture.

use std::io::Cursor;

use fsw_core::model::{Collar, CrestPlace, Kit, KitPattern, SponsorPlace, SponsorSize};
use fsw_core::studio::{BrandPart, Place, Target};
use image::{imageops, Rgba, RgbaImage};

use super::{dir_for, load, PortraitState};

const SIZE: u32 = 1024;
/// Short-sleeve shirt outline in 100 x 100 units.
const SHIRT: &[(f32, f32)] = &[
    (30.0, 6.0),
    (12.0, 14.0),
    (2.0, 36.0),
    (16.0, 42.0),
    (20.0, 34.0),
    (20.0, 94.0),
    (80.0, 94.0),
    (80.0, 34.0),
    (84.0, 42.0),
    (98.0, 36.0),
    (88.0, 14.0),
    (70.0, 6.0),
    (66.0, 11.0),
    (61.0, 15.0),
    (55.5, 17.4),
    (50.0, 18.0),
    (44.5, 17.4),
    (39.0, 15.0),
    (34.0, 11.0),
];
/// Long-sleeved goalkeeper shirt outline in 100 x 100 units.
const LONG_SHIRT: &[(f32, f32)] = &[
    (30.0, 6.0),
    (12.0, 14.0),
    (2.0, 44.0),
    (3.5, 86.0),
    (14.5, 86.0),
    (17.5, 48.0),
    (20.0, 34.0),
    (20.0, 94.0),
    (80.0, 94.0),
    (80.0, 34.0),
    (82.5, 48.0),
    (85.5, 86.0),
    (96.5, 86.0),
    (98.0, 44.0),
    (88.0, 14.0),
    (70.0, 6.0),
    (66.0, 11.0),
    (61.0, 15.0),
    (55.5, 17.4),
    (50.0, 18.0),
    (44.5, 17.4),
    (39.0, 15.0),
    (34.0, 11.0),
];
const LEFT_SLEEVE: &[(f32, f32)] = &[(30.0, 6.0), (10.0, 12.0), (0.0, 36.0), (1.0, 88.0), (16.0, 88.0), (20.0, 34.0), (20.0, 22.0)];
const RIGHT_SLEEVE: &[(f32, f32)] = &[(70.0, 6.0), (90.0, 12.0), (100.0, 36.0), (99.0, 88.0), (84.0, 88.0), (80.0, 34.0), (80.0, 22.0)];
const SASH: &[(f32, f32)] = &[(14.0, 10.0), (34.0, 6.0), (92.0, 96.0), (70.0, 100.0)];
const CHEVRON: &[(f32, f32)] = &[(18.0, 34.0), (50.0, 58.0), (82.0, 34.0), (82.0, 48.0), (50.0, 72.0), (18.0, 48.0)];
/// The flaps of a polo collar.
const FLAPS: &[(f32, f32)] = &[
    (30.0, 4.0),
    (25.0, 12.0),
    (39.0, 26.0),
    (50.0, 17.0),
    (61.0, 26.0),
    (75.0, 12.0),
    (70.0, 4.0),
    (66.0, 10.0),
    (58.0, 15.5),
    (50.0, 17.0),
    (42.0, 15.5),
    (34.0, 10.0),
];
/// How many points round off the neck, the last ones of both outlines.
const NECK: usize = 7;

fn inside(poly: &[(f32, f32)], x: f32, y: f32) -> bool {
    let mut c = false;
    let n = poly.len();
    let mut j = n - 1;
    for i in 0..n {
        let (xi, yi) = poly[i];
        let (xj, yj) = poly[j];
        if (yi > y) != (yj > y) && x < (xj - xi) * (y - yi) / (yj - yi) + xi {
            c = !c;
        }
        j = i;
    }
    c
}

fn hex(s: &str) -> Rgba<u8> {
    let h = s.trim().trim_start_matches('#');
    let expanded;
    let h = if h.len() == 3 {
        let b = h.as_bytes();
        expanded = format!("{0}{0}{1}{1}{2}{2}", b[0] as char, b[1] as char, b[2] as char);
        expanded.as_str()
    } else {
        h
    };
    let v = |i: usize| h.get(i..i + 2).and_then(|x| u8::from_str_radix(x, 16).ok()).unwrap_or(128);
    Rgba([v(0), v(2), v(4), 255])
}

fn shade(c: Rgba<u8>, f: f32) -> Rgba<u8> {
    let m = |v: u8| ((f32::from(v) * f).clamp(0.0, 255.0)) as u8;
    Rgba([m(c.0[0]), m(c.0[1]), m(c.0[2]), 255])
}

/// How far x is from the nearest multiple of a length.
fn wave(x: f32, every: f32) -> f32 {
    ((x / every + 0.5).rem_euclid(1.0) - 0.5).abs() * every
}

/// Whether a point of the shirt (in 100-unit space) is on the club's pattern,
/// made `more` units bigger all round. The menus draw the same shapes
/// (`src/components/Kit.tsx`).
fn on_pattern(pattern: KitPattern, x: f32, y: f32, more: f32) -> bool {
    let near = |v: f32, at: &[f32], half: f32| at.iter().any(|c| (v - c).abs() < half + more);
    let grown = |poly: &[(f32, f32)]| {
        let d = more * 0.8;
        inside(poly, x, y) || (more > 0.0 && [(d, 0.0), (-d, 0.0), (0.0, d), (0.0, -d)].iter().any(|(i, j)| inside(poly, x + i, y + j)))
    };
    let sleeve = inside(LEFT_SLEEVE, x, y) || inside(RIGHT_SLEEVE, x, y);
    match pattern {
        KitPattern::Plain | KitPattern::ContrastSleeves | KitPattern::Fade => false,
        KitPattern::Stripes => near(x, &[10.0, 30.0, 50.0, 70.0, 90.0], 5.0),
        KitPattern::Pinstripes => near(x, &[20.0, 30.0, 40.0, 50.0, 60.0, 70.0, 80.0], 0.6),
        KitPattern::Hoops => near(y, &[28.0, 48.0, 68.0, 88.0], 6.0),
        KitPattern::Halves => x >= 50.0 - more,
        KitPattern::Sash => grown(SASH),
        KitPattern::Chevron => grown(CHEVRON),
        KitPattern::WideStripes => near(x, &[32.5, 67.5], 8.5),
        KitPattern::CentreStripe => near(x, &[50.0], 12.0),
        KitPattern::ChestBand => near(y, &[50.0], 10.0),
        KitPattern::Quarters if sleeve => x < 50.0,
        KitPattern::Quarters => (x >= 50.0 - more && y < 52.0 + more) || (x < 50.0 + more && y >= 52.0 - more),
        KitPattern::Checks => {
            let (cx, cy) = (wave(x - 8.0, 24.0) - 6.0, wave(y - 10.0, 24.0) - 6.0);
            cx * cy > 0.0 || cx.abs().min(cy.abs()) < more
        }
        KitPattern::Diamonds => wave(x - 5.0, 18.0) / 9.0 + wave(y - 14.0, 28.0) / 14.0 < 1.0 + more * 0.13,
        KitPattern::Diagonals => wave(y - 0.83 * x - 12.0, 25.0) < 6.0 + more * 1.3,
        KitPattern::Zigzag => wave(y - (wave(x + 6.0, 16.0) - 8.0) - 13.0, 20.0) < 5.0 + more * 1.4,
        KitPattern::Yoke => y < 39.0 + more,
    }
}

/// The slanted or long ends of the sleeves.
fn on_cuff(long_sleeve: bool, x: f32, y: f32) -> bool {
    if long_sleeve {
        return y >= 82.0 && (x <= 17.0 || x >= 83.0);
    }
    // Slanted short-sleeve cuff trim near (2,36)-(16,42) and (98,36)-(84,42).
    let out = if x < 50.0 { x } else { 100.0 - x };
    out < 18.0 && (y - 36.0 - (out - 2.0) * (6.0 / 14.0)).abs() < 2.1
}

fn on_collar(collar: Collar, x: f32, y: f32) -> bool {
    let out = (x - 50.0).abs();
    let round = |half: f32| out <= 20.0 && (y - 6.0 - 12.0 * (1.0 - (out / 20.0).powi(2))).abs() < half;
    match collar {
        Collar::Crew => round(2.6),
        Collar::Stand => round(5.5),
        // Along the sides of the V from (30,6) down to (50,29).
        Collar::VNeck => y < 36.0 && ((y - 29.0) + out * 1.15).abs() < 6.0,
        Collar::VInsert => round(2.6) || ((10.0..33.0).contains(&y) && out < (33.0 - y) * 0.69 && out < 20.0),
        Collar::Polo => inside(FLAPS, x, y),
    }
}

/// A kit's colours, ready for a picture.
struct Flat {
    pattern: KitPattern,
    collar: Collar,
    long_sleeve: bool,
    shirt: Rgba<u8>,
    second: Rgba<u8>,
    edge: Option<Rgba<u8>>,
    sleeves: Option<Rgba<u8>>,
    cuffs: Option<Rgba<u8>>,
    sides: Option<Rgba<u8>>,
    collar_colour: Rgba<u8>,
}

impl Flat {
    fn of(kit: &Kit, long_sleeve: bool) -> Flat {
        let d = &kit.details;
        let usual = |detail: &str, usual: &str| kit.colour(detail, usual).map(hex);
        // A part that is not there unless it has a colour.
        let extra = |detail: &str| if detail.is_empty() { None } else { kit.colour(detail, "").map(hex) };
        let second = usual(&d.pattern_colour, &kit.secondary).unwrap_or_else(|| hex(&kit.secondary));
        Flat {
            pattern: kit.pattern,
            collar: d.collar,
            long_sleeve,
            shirt: hex(&kit.primary),
            second,
            edge: extra(&d.pattern_edge),
            sleeves: extra(&d.sleeves).or((kit.pattern == KitPattern::ContrastSleeves).then_some(second)),
            cuffs: usual(&d.cuffs, &kit.secondary),
            sides: extra(&d.sides),
            collar_colour: usual(&d.collar_colour, &kit.secondary).unwrap_or(second),
        }
    }

    fn at(&self, x: f32, y: f32) -> Rgba<u8> {
        if on_collar(self.collar, x, y) {
            return self.collar_colour;
        }
        if let Some(c) = self.cuffs.filter(|_| on_cuff(self.long_sleeve, x, y)) {
            return c;
        }
        if let Some(c) = self.sleeves.filter(|_| inside(LEFT_SLEEVE, x, y) || inside(RIGHT_SLEEVE, x, y)) {
            return c;
        }
        // Panels below the arms, wider towards the chest.
        let side = 30.0 - (x - 50.0).abs();
        if let Some(c) = self.sides.filter(|_| (0.0..4.0 + 1.3 * (1.0 - ((y - 64.0) / 26.0).powi(2))).contains(&side) && y > 40.0) {
            return c;
        }
        if self.pattern == KitPattern::Fade {
            let t = ((y - 36.0) / 58.0).clamp(0.0, 1.0);
            let mix = |i: usize| (f32::from(self.shirt.0[i]) * (1.0 - t) + f32::from(self.second.0[i]) * t) as u8;
            return Rgba([mix(0), mix(1), mix(2), 255]);
        }
        if on_pattern(self.pattern, x, y, 0.0) {
            return self.second;
        }
        match self.edge {
            Some(c) if on_pattern(self.pattern, x, y, 1.5) => c,
            _ => self.shirt,
        }
    }
}

/// The outline of a shirt. A V-neck is cut deeper than the rest.
fn outline(kit: &Kit, long_sleeve: bool) -> Vec<(f32, f32)> {
    let mut poly = if long_sleeve { LONG_SHIRT } else { SHIRT }.to_vec();
    if kit.details.collar == Collar::VNeck {
        poly.truncate(poly.len() - NECK);
        poly.push((50.0, 29.0));
    }
    poly
}

/// The flat shirt, rendered with 2x2 supersampled anti-aliasing on a light grey background.
fn draw_shirt(kit: &Kit, long_sleeve: bool) -> RgbaImage {
    let poly = &outline(kit, long_sleeve)[..];
    let bg = Rgba([236, 237, 240, 255]);
    let flat = Flat::of(kit, long_sleeve);
    let edge = shade(flat.shirt, 0.55);
    let scale = SIZE as f32 / 100.0;
    let mut img = RgbaImage::from_pixel(SIZE, SIZE, bg);
    let d = 0.42;
    const SUB: [(f32, f32); 4] = [(0.25, 0.25), (0.75, 0.25), (0.25, 0.75), (0.75, 0.75)];
    for py in 0..SIZE {
        for px in 0..SIZE {
            // Fast reject pixels clearly outside the shirt bounding box.
            let cx = (px as f32 + 0.5) / scale;
            let cy = (py as f32 + 0.5) / scale;
            if !(1.0..=99.0).contains(&cx) || !(4.5..=95.5).contains(&cy) {
                continue;
            }
            let mut sum = [0u32; 3];
            let mut any_in = false;
            for (ox, oy) in SUB {
                let x = (px as f32 + ox) / scale;
                let y = (py as f32 + oy) / scale;
                let col = if !inside(poly, x, y) {
                    bg
                } else {
                    any_in = true;
                    let border = !inside(poly, x - d, y) || !inside(poly, x + d, y) || !inside(poly, x, y - d) || !inside(poly, x, y + d);
                    if border {
                        edge
                    } else {
                        let base = flat.at(x, y);
                        // Subtle cylindrical torso curvature + top-left directional highlight.
                        let torso_curve = if (20.0..=80.0).contains(&x) {
                            1.0 - 0.055 * ((x - 50.0) / 30.0).powi(2)
                        } else {
                            0.97
                        };
                        let light = (1.04 - 0.065 * ((x / 100.0) * 0.45 + (y / 100.0) * 0.55)) * torso_curve;
                        shade(base, light)
                    }
                };
                sum[0] += u32::from(col.0[0]);
                sum[1] += u32::from(col.0[1]);
                sum[2] += u32::from(col.0[2]);
            }
            if any_in {
                img.put_pixel(px, py, Rgba([(sum[0] / 4) as u8, (sum[1] / 4) as u8, (sum[2] / 4) as u8, 255]));
            }
        }
    }
    img
}

/// Makes an opaque white logo background see-through: everything near-white
/// that touches the edge of the picture. Logos that already have a
/// transparent border are left untouched so white logos and white crest
/// borders are preserved intact.
fn knock_out_white(mut img: RgbaImage) -> RgbaImage {
    let (w, h) = img.dimensions();
    if w == 0 || h == 0 {
        return img;
    }
    // If the image already has transparent border pixels, assume the logo already carries its own alpha matte.
    let mut has_transparent_edge = false;
    for x in 0..w {
        if img.get_pixel(x, 0).0[3] < 16 || img.get_pixel(x, h - 1).0[3] < 16 {
            has_transparent_edge = true;
            break;
        }
    }
    if !has_transparent_edge {
        for y in 0..h {
            if img.get_pixel(0, y).0[3] < 16 || img.get_pixel(w - 1, y).0[3] < 16 {
                has_transparent_edge = true;
                break;
            }
        }
    }
    if has_transparent_edge {
        return img;
    }
    let white = |p: &Rgba<u8>| p.0[0] > 232 && p.0[1] > 232 && p.0[2] > 232;
    let mut seen = vec![false; (w * h) as usize];
    let mut stack: Vec<(u32, u32)> = Vec::new();
    for x in 0..w {
        stack.push((x, 0));
        stack.push((x, h - 1));
    }
    for y in 0..h {
        stack.push((0, y));
        stack.push((w - 1, y));
    }
    while let Some((x, y)) = stack.pop() {
        let i = (y * w + x) as usize;
        if seen[i] || !white(img.get_pixel(x, y)) {
            continue;
        }
        seen[i] = true;
        img.get_pixel_mut(x, y).0[3] = 0;
        if x > 0 {
            stack.push((x - 1, y));
        }
        if y > 0 {
            stack.push((x, y - 1));
        }
        if x + 1 < w {
            stack.push((x + 1, y));
        }
        if y + 1 < h {
            stack.push((x, y + 1));
        }
    }
    // Softly feather anti-aliased near-white fringe pixels directly bordering knocked-out pixels.
    let mut fringe = Vec::new();
    for y in 0..h {
        for x in 0..w {
            let i = (y * w + x) as usize;
            if seen[i] {
                continue;
            }
            let p = *img.get_pixel(x, y);
            let min_c = p.0[0].min(p.0[1]).min(p.0[2]);
            if min_c <= 200 {
                continue;
            }
            let touches_bg = (x > 0 && seen[(y * w + x - 1) as usize])
                || (x + 1 < w && seen[(y * w + x + 1) as usize])
                || (y > 0 && seen[((y - 1) * w + x) as usize])
                || (y + 1 < h && seen[((y + 1) * w + x) as usize]);
            if touches_bg {
                let keep = ((235u16.saturating_sub(u16::from(min_c))) * 255 / 35).min(255) as u8;
                fringe.push((x, y, keep));
            }
        }
    }
    for (x, y, a) in fringe {
        let px = img.get_pixel_mut(x, y);
        px.0[3] = px.0[3].min(a);
    }
    img
}

/// Trims see-through edges so a logo fills the space it is given.
fn trim(img: RgbaImage) -> RgbaImage {
    let (w, h) = img.dimensions();
    let (mut x0, mut y0, mut x1, mut y1) = (w, h, 0, 0);
    for (x, y, p) in img.enumerate_pixels() {
        if p.0[3] > 24 {
            x0 = x0.min(x);
            y0 = y0.min(y);
            x1 = x1.max(x);
            y1 = y1.max(y);
        }
    }
    if x1 <= x0 || y1 <= y0 {
        return img;
    }
    imageops::crop_imm(&img, x0, y0, x1 - x0 + 1, y1 - y0 + 1).to_image()
}

/// The picture filling a slot of a club or company (its crest or logo), if
/// the player has made or uploaded one.
pub(super) fn picture(p: &PortraitState, seed: u64, target: Target, slot: &str) -> Option<Vec<u8>> {
    let dir = dir_for(p, seed, target);
    let lib = load(&dir);
    let pic = lib.chosen(slot)?;
    std::fs::read(dir.join(format!("{}.png", pic.id))).ok()
}

/// A logo in one colour.
fn one_colour(mut img: RgbaImage, c: Rgba<u8>) -> RgbaImage {
    for p in img.pixels_mut() {
        p.0[..3].copy_from_slice(&c.0[..3]);
    }
    img
}

/// A logo ready to paste: background gone, edges trimmed.
fn logo(bytes: &[u8]) -> Option<RgbaImage> {
    let img = super::decode_image(bytes).ok()?;
    let img = if img.width() > 512 || img.height() > 512 { img.resize(512, 512, imageops::FilterType::Lanczos3) } else { img };
    Some(trim(knock_out_white(img.to_rgba8())))
}

/// A crest or logo as the match view prints it on shirts and boards: the
/// same clean cut-out as on the flat kits, as a PNG data URL.
pub(super) fn cut_out(bytes: &[u8]) -> Option<String> {
    let mut out = Vec::new();
    image::DynamicImage::ImageRgba8(logo(bytes)?).write_to(&mut Cursor::new(&mut out), image::ImageFormat::Png).ok()?;
    Some(super::data_url(&out))
}

/// Pastes `img` to fit in a box (centre and size in 100-unit space), clipped to the shirt silhouette.
fn paste(canvas: &mut RgbaImage, poly: &[(f32, f32)], img: &RgbaImage, cx: f32, cy: f32, bw: f32, bh: f32) {
    let scale = SIZE as f32 / 100.0;
    let (bw, bh) = (bw * scale, bh * scale);
    let r = (bw / img.width().max(1) as f32).min(bh / img.height().max(1) as f32);
    let (w, h) = (((img.width() as f32 * r) as u32).max(1), ((img.height() as f32 * r) as u32).max(1));
    let small = imageops::resize(img, w, h, imageops::FilterType::Lanczos3);
    let ox = (cx * scale - w as f32 / 2.0).round() as i64;
    let oy = (cy * scale - h as f32 / 2.0).round() as i64;
    let (cw, ch) = canvas.dimensions();
    for sy in 0..h {
        let dy = oy + sy as i64;
        if dy < 0 || dy >= ch as i64 {
            continue;
        }
        for sx in 0..w {
            let dx = ox + sx as i64;
            if dx < 0 || dx >= cw as i64 {
                continue;
            }
            if !inside(poly, dx as f32 / scale, dy as f32 / scale) {
                continue;
            }
            let src = *small.get_pixel(sx, sy);
            if src.0[3] == 0 {
                continue;
            }
            let dst = canvas.get_pixel_mut(dx as u32, dy as u32);
            let sa = f32::from(src.0[3]) / 255.0;
            let inv = 1.0 - sa;
            for ch_i in 0..3 {
                dst.0[ch_i] = (f32::from(src.0[ch_i]) * sa + f32::from(dst.0[ch_i]) * inv).round().clamp(0.0, 255.0) as u8;
            }
        }
    }
}

/// The flat kit with every logo the player has a picture for. Returns the
/// PNG and the parts that had no picture (named in words instead).
pub(super) fn flat_kit<'a>(
    p: &PortraitState,
    seed: u64,
    kit: &Kit,
    parts: &'a [BrandPart],
    long_sleeve: bool,
) -> Result<(Vec<u8>, Vec<&'a BrandPart>), String> {
    let poly = &outline(kit, long_sleeve)[..];
    let d = &kit.details;
    let centred = d.crest_place == CrestPlace::Centre;
    let size = match d.sponsor_size {
        SponsorSize::Small => 0.68,
        SponsorSize::Regular => 1.0,
        SponsorSize::Large => 1.16,
    };
    // A high sponsor stays clear of the crest.
    let (chest_y, room) = match (d.sponsor_place, centred) {
        (SponsorPlace::Middle, false) => (50.0, 24.0),
        (SponsorPlace::Middle, true) => (51.0, 18.0),
        (SponsorPlace::High, false) => (44.0, 13.0),
        (SponsorPlace::High, true) => (47.0, 12.0),
        (SponsorPlace::Low, _) => (68.0, 24.0),
    };
    let crest_y = match d.collar {
        Collar::VNeck | Collar::VInsert | Collar::Polo => 35.0,
        _ => 30.0,
    };
    let mut img = draw_shirt(kit, long_sleeve);
    let mut missing = Vec::new();
    for part in parts {
        let Some(l) = picture(p, seed, part.target, part.slot).and_then(|b| logo(&b)) else {
            missing.push(part);
            continue;
        };
        // The wearer's left is the viewer's right.
        match part.place {
            Place::Crest if centred => paste(&mut img, poly, &l, 50.0, crest_y, 12.0, if crest_y > 30.0 { 10.0 } else { 13.0 }),
            Place::Crest => paste(&mut img, poly, &l, 64.0, 30.0, 12.0, 13.0),
            Place::Maker => paste(&mut img, poly, &l, 36.0, 30.0, 10.0, 8.0),
            Place::Chest => {
                let l = match kit.colour(&d.sponsor_colour, "").filter(|c| !c.is_empty()) {
                    Some(c) => one_colour(l, hex(c)),
                    None => l,
                };
                paste(&mut img, poly, &l, 50.0, chest_y, 40.0 * size, (16.0 * size).min(room));
            }
            Place::Sleeve => paste(&mut img, poly, &l, 86.5, 27.5, 7.5, 6.5),
            Place::Scene => {}
        }
    }
    let mut out = Vec::new();
    image::DynamicImage::ImageRgba8(img).write_to(&mut Cursor::new(&mut out), image::ImageFormat::Png).map_err(|e| e.to_string())?;
    Ok((out, missing))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_shirt_has_its_colours_and_a_see_through_logo_background() {
        let kit = Kit::new("#c8102e".into(), "#ffffff".into(), KitPattern::Stripes);
        let img = draw_shirt(&kit, false);
        let scale = SIZE as f32 / 100.0;
        let px = |x: f32, y: f32| *img.get_pixel((x * scale) as u32, (y * scale) as u32);
        // Background, a red panel and a symmetric white centre stripe.
        assert_eq!(px(1.0, 90.0), Rgba([236, 237, 240, 255]));
        assert!(px(40.0, 60.0).0[0] > 150 && px(40.0, 60.0).0[1] < 60);
        assert!(px(50.0, 60.0).0[1] > 200);

        // Long-sleeve goalkeeper shirt extends down to the wrist with contrast cuff.
        let gk = draw_shirt(&kit, true);
        let gk_wrist = *gk.get_pixel((9.0 * scale) as u32, (83.5 * scale) as u32);
        assert!(gk_wrist.0[0] > 200 && gk_wrist.0[1] > 200, "long sleeve wrist should have white cuff: {gk_wrist:?}");

        // The same shirt with everything that the editor can add to it.
        let mut own = kit.clone();
        own.pattern = KitPattern::WideStripes;
        own.details.collar = Collar::VNeck;
        own.details.sleeves = "#112233".into();
        own.details.cuffs = "none".into();
        own.details.sides = "#00ff00".into();
        own.details.pattern_edge = "#0000ff".into();
        let img = draw_shirt(&own, false);
        let px = |x: f32, y: f32| *img.get_pixel((x * scale) as u32, (y * scale) as u32);
        assert_eq!(px(50.0, 20.0), Rgba([236, 237, 240, 255]), "the V is cut out");
        assert!(px(32.5, 70.0).0[1] > 200, "a wide stripe");
        assert!(px(42.0, 70.0).0[2] > 200 && px(42.0, 70.0).0[0] < 40, "its edge");
        assert!(px(50.0, 70.0).0[0] > 150 && px(50.0, 70.0).0[1] < 60, "the shirt between the stripes");
        assert!(px(22.0, 70.0).0[1] > 200 && px(22.0, 70.0).0[0] < 40, "the side");
        assert!(px(9.0, 34.0).0[0] < 40 && px(9.0, 34.0).0[2] < 80, "the sleeve");

        let mut logo = RgbaImage::from_pixel(40, 40, Rgba([255, 255, 255, 255]));
        for y in 10..30 {
            for x in 10..30 {
                logo.put_pixel(x, y, Rgba([0, 0, 200, 255]));
            }
        }
        let out = trim(knock_out_white(logo));
        assert_eq!(out.dimensions(), (20, 20));
        assert_eq!(out.get_pixel(0, 0).0[3], 255);
    }

    #[test]
    fn a_match_logo_is_a_trimmed_see_through_png() {
        let mut img = RgbaImage::from_pixel(60, 40, Rgba([255, 255, 255, 255]));
        for y in 15..25 {
            for x in 10..40 {
                img.put_pixel(x, y, Rgba([200, 0, 0, 255]));
            }
        }
        let mut png = Vec::new();
        image::DynamicImage::ImageRgba8(img).write_to(&mut Cursor::new(&mut png), image::ImageFormat::Png).unwrap();
        let url = cut_out(&png).unwrap();
        let data = url.strip_prefix("data:image/png;base64,").unwrap();
        let bytes = base64::Engine::decode(&base64::engine::general_purpose::STANDARD, data).unwrap();
        assert_eq!(image::load_from_memory(&bytes).unwrap().to_rgba8().dimensions(), (30, 10));
        assert!(cut_out(b"not a picture").is_none());
    }

    #[test]
    fn transparent_white_logo_is_not_erased() {
        let mut logo = RgbaImage::from_pixel(40, 40, Rgba([0, 0, 0, 0]));
        for y in 10..30 {
            for x in 10..30 {
                logo.put_pixel(x, y, Rgba([255, 255, 255, 255]));
            }
        }
        let out = trim(knock_out_white(logo));
        assert_eq!(out.dimensions(), (20, 20));
        assert_eq!(*out.get_pixel(10, 10), Rgba([255, 255, 255, 255]));
    }
}
