//! AI portrait prompts. A prompt is built only from database fields (age,
//! skin tone, hair, build, height, kit colours) under one fixed style guide,
//! using appearance rather than the person’s name.

use serde::{Deserialize, Serialize};

use crate::model::{Appearance, Build, FacialHair, Id, VisualDna, World};
use crate::rng::hash_str;

/// The fixed style guide: one art style, one framing, a plain background.
pub const STYLE: &str = "head and shoulders portrait, facing the camera, neutral expression, plain light grey studio background, soft even lighting, \
     digital painting, clean illustrated style, sports trading card look";

pub const NEGATIVE: &str = "text, logo, watermark, badge, crest, sponsor, signature, extra people, hands, blurry, distorted face, cropped head, nsfw";

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(tag = "kind", content = "id", rename_all = "snake_case")]
pub enum Subject {
    Player(Id),
    Staff(Id),
    Owner(Id),
}

impl Subject {
    pub fn key(self) -> String {
        match self {
            Subject::Player(i) => format!("player-{i}"),
            Subject::Staff(i) => format!("staff-{i}"),
            Subject::Owner(i) => format!("owner-{i}"),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct PortraitSpec {
    pub subject: Subject,
    pub prompt: String,
    pub negative: String,
    pub seed: u32,
    /// Changes when anything in the prompt changes, so a stale image is redrawn.
    pub version: u64,
}

pub(crate) fn skin_words(tone: u8) -> &'static str {
    match tone {
        1 => "very fair skin",
        2 => "fair skin",
        3 => "light olive skin",
        4 => "medium brown skin",
        5 => "brown skin",
        _ => "dark brown skin",
    }
}

pub(crate) fn build_words(b: Build) -> &'static str {
    match b {
        Build::Slim => "slim build",
        Build::Lean => "lean build",
        Build::Athletic => "athletic build",
        Build::Stocky => "stocky build",
        Build::Powerful => "powerful broad-shouldered build",
    }
}

pub(crate) fn colour_words(hex: &str) -> &'static str {
    let h = hex.trim().trim_start_matches('#');
    let expanded;
    let h = if h.len() == 3 {
        let b = h.as_bytes();
        expanded = format!("{0}{0}{1}{1}{2}{2}", b[0] as char, b[1] as char, b[2] as char);
        expanded.as_str()
    } else {
        h
    };
    let Ok(n) = u32::from_str_radix(h, 16) else { return "navy" };
    let (r, g, b) = (((n >> 16) & 255) as f32, ((n >> 8) & 255) as f32, (n & 255) as f32);
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    if max < 48.0 {
        return "black";
    }
    if min > 210.0 {
        return "white";
    }
    if max - min < 22.0 {
        return "grey";
    }
    if r >= g && r >= b {
        if g > 140.0 && b < 110.0 {
            if r < 225.0 && g < 195.0 {
                "gold"
            } else {
                "yellow"
            }
        } else if g > 90.0 && b < 80.0 {
            "orange"
        } else if b > 120.0 && r > 180.0 {
            "pink"
        } else if r < 145.0 || b > 85.0 {
            "maroon"
        } else {
            "red"
        }
    } else if g >= r && g >= b {
        if r > 160.0 && b < 110.0 {
            "yellow"
        } else if b > 105.0 && (g - b).abs() < 45.0 {
            "teal"
        } else {
            "green"
        }
    } else if r > 120.0 {
        "purple"
    } else if g > 140.0 {
        "sky blue"
    } else if b < 115.0 && g < 70.0 {
        "navy"
    } else {
        "blue"
    }
}

/// Natural hair wording that avoids contradictions like "brown clean bald hair".
pub(crate) fn hair_words(colour: &str, style: &str) -> String {
    let c = colour.trim().to_lowercase();
    let s = style.trim().to_lowercase();
    if s.contains("bald") {
        return "clean-shaven bald head".into();
    }
    if s == "shaved" {
        return "closely shaved head".into();
    }
    if s.contains("headband") {
        return if c.is_empty() { "medium hair with a headband".into() } else { format!("{c} hair with a headband") };
    }
    if s.contains("receding") {
        return if c.is_empty() { "receding hairline".into() } else { format!("receding {c} hair") };
    }
    if s == "horseshoe" {
        return if c.is_empty() { "bald on top with hair at the sides".into() } else { format!("bald on top with {c} hair at the sides") };
    }
    if s.contains("buzz") {
        return if c.is_empty() { "short buzz cut".into() } else { format!("{c} buzz cut") };
    }
    if c.is_empty() {
        format!("{s} hair")
    } else if s.is_empty() {
        format!("{c} hair")
    } else {
        format!("{c} {s} hair")
    }
}

fn look(world: &World, subject: Subject) -> Option<(&Appearance, u32, Option<Id>, &'static str)> {
    let today = world.meta.current_date.unwrap_or(world.meta.start_date);
    match subject {
        Subject::Player(i) => world.player(i).map(|p| (&p.appearance, p.person.birth_date.age_on(today), p.club_id, "footballer in a plain training shirt")),
        Subject::Staff(i) => world.staff.iter().find(|s| s.id == i).map(|s| {
            let attire = if s.role.is_board() {
                "football club executive in a smart dark suit"
            } else {
                "football coach in a plain club jacket"
            };
            (&s.appearance, s.person.birth_date.age_on(today), s.club_id, attire)
        }),
        Subject::Owner(i) => world.owner(i).map(|o| {
            (&o.appearance, o.person.birth_date.age_on(today), world.clubs.iter().find(|c| c.owner_id == i).map(|c| c.id), "businessperson in a dark suit")
        }),
    }
}

/// The prompt for a person, or `None` when they do not exist.
pub fn spec(world: &World, subject: Subject) -> Option<PortraitSpec> {
    let (a, age, club, role) = look(world, subject)?;
    let is_gk = match subject {
        Subject::Player(i) => world.player(i).is_some_and(|p| p.position == crate::model::Position::GK),
        _ => false,
    };
    let shirt = club
        .filter(|_| !matches!(subject, Subject::Owner(_)))
        .and_then(|c| world.club(c))
        .map(|c| {
            let kit = if is_gk { crate::career::kit_design::keeper(c) } else { c.home_kit.clone() };
            format!(", wearing {} and {}", colour_words(&kit.primary), colour_words(&kit.secondary))
        })
        .unwrap_or_default();
    let noun = if matches!(subject, Subject::Player(_)) { "man" } else { "person" };
    let prompt = format!(
        "{STYLE}. A {age}-year-old {noun}, {role}{shirt}, {}, {}, {}, {} cm tall.",
        skin_words(a.skin_tone),
        hair_words(&a.hair_colour, &a.hair_style),
        build_words(a.build),
        a.height_cm,
    );
    let seed = (a.face_seed ^ (a.face_seed >> 32)) as u32;
    // The version comes from the prompt without the visual DNA, so portraits
    // drawn before it existed stay current; new ones get the detail.
    let version = hash_str(&format!("{prompt}|{seed}"));
    let prompt = format!("{prompt}{}", dna_words(&a.dna));
    Some(PortraitSpec { subject, prompt, negative: NEGATIVE.into(), seed, version })
}

/// Face details from the visual DNA, so every image of a person matches.
pub(crate) fn dna_words(d: &VisualDna) -> String {
    let mut parts: Vec<String> = Vec::new();
    if let Some(e) = d.eye_colour {
        let shape = d.eye_shape.map(|s| format!("{} ", s.label().to_lowercase())).unwrap_or_default();
        parts.push(format!("{shape}{} eyes", e.label().to_lowercase()));
    }
    if let Some(f) = d.face_shape {
        parts.push(format!("{} face", f.label().to_lowercase()));
    }
    if let Some(j) = d.jaw {
        parts.push(format!("{} jaw", j.label().to_lowercase()));
    }
    if let Some(n) = d.nose {
        parts.push(format!("{} nose", n.label().to_lowercase()));
    }
    if let Some(t) = d.hair_texture {
        parts.push(format!("{} hair texture", t.label().to_lowercase()));
    }
    match (d.facial_hair, d.beard_length) {
        (Some(FacialHair::CleanShaven), _) => parts.push("clean-shaven".into()),
        (Some(f), Some(l)) => parts.push(format!("{} {}", l.label().to_lowercase(), f.label().to_lowercase())),
        (Some(f), None) => parts.push(f.label().to_lowercase()),
        _ => {}
    }
    if parts.is_empty() {
        String::new()
    } else {
        format!(" Details: {}.", parts.join(", "))
    }
}

/// Who to draw, most wanted first: the career club's squad and staff, then
/// the rest of the league, then everyone.
pub fn queue(world: &World, club: Option<Id>, scope: Scope) -> Vec<Subject> {
    let mut out: Vec<Subject> = Vec::new();
    let add_club = |c: Id, out: &mut Vec<Subject>| {
        let mut squad: Vec<&crate::model::Player> = world.squad(c).collect();
        squad.sort_by(|a, b| b.ability.cmp(&a.ability).then(a.id.cmp(&b.id)));
        out.extend(squad.into_iter().map(|p| Subject::Player(p.id)));
        out.extend(world.club_staff(c).map(|s| Subject::Staff(s.id)));
        if let Some(cl) = world.club(c) {
            out.push(Subject::Owner(cl.owner_id));
        }
    };
    if let Some(c) = club {
        add_club(c, &mut out);
    }
    if scope == Scope::OwnClub {
        return out;
    }
    let comp = club.and_then(|c| world.club(c)).map(|c| c.competition_id);
    let mut clubs: Vec<&crate::model::Club> = world.clubs.iter().filter(|c| Some(c.id) != club).collect();
    clubs.sort_by_key(|c| (Some(c.competition_id) != comp, c.tier, c.id));
    for c in clubs {
        if scope == Scope::League && Some(c.competition_id) != comp {
            break;
        }
        add_club(c.id, &mut out);
    }
    out
}

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Scope {
    #[default]
    OwnClub,
    League,
    World,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{generate, Pack};

    #[test]
    fn prompts_come_from_appearance_fields_only() {
        let pack = Pack::england();
        let world = generate(&pack, 7);
        let club = world.clubs[0].id;
        let q = queue(&world, Some(club), Scope::OwnClub);
        assert!(q.len() > 20);
        for s in q.iter().take(30) {
            let spec = spec(&world, *s).expect("a prompt");
            let name = match *s {
                Subject::Player(i) => world.player(i).unwrap().person.clone(),
                Subject::Staff(i) => world.staff.iter().find(|x| x.id == i).unwrap().person.clone(),
                Subject::Owner(i) => world.owner(i).unwrap().person.clone(),
            };
            assert!(!spec.prompt.contains(&name.last_name), "{}", spec.prompt);
            assert!(spec.prompt.starts_with(STYLE));
        }
        let world_q = queue(&world, Some(club), Scope::World);
        assert!(world_q.len() > q.len() * 50);
        assert_eq!(&world_q[..q.len()], &q[..], "own club first");
    }
}
