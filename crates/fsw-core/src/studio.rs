//! The image studio: every picture a player keeps for a person or a club.
//!
//! This module is pure: it knows who can have pictures ([`Target`]), which
//! kinds of picture there are ([`presets`]), the art styles, the edit recipes
//! (such as "put them in the club's home kit") and how to word a prompt for
//! each. It also holds a person's or club's gallery ([`Library`]). Reading and
//! writing files and running the image models happen in the desktop app.

use serde::{Deserialize, Serialize};

use crate::career::facilities::Kind as FacilityKind;
use crate::career::Career;
use crate::model::{Id, Position, World};
use crate::portrait::{build_words, colour_words, dna_words, hair_words, skin_words};
use crate::rng::hash_str;
use crate::talk::Who;

/// Who or what a picture belongs to: anyone in the world, or a club.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[serde(tag = "kind", content = "id", rename_all = "snake_case")]
pub enum Target {
    User,
    Player(Id),
    Staff(Id),
    Owner(Id),
    Agent(Id),
    Journalist(Id),
    Referee(Id),
    Club(Id),
    /// A sponsor company (its logo), by its id in the career's companies.
    Sponsor(u32),
}

impl Target {
    /// A file-safe key, such as `player-12` or `club-3`.
    pub fn key(self) -> String {
        match self {
            Target::User => "user".into(),
            Target::Player(i) => format!("player-{i}"),
            Target::Staff(i) => format!("staff-{i}"),
            Target::Owner(i) => format!("owner-{i}"),
            Target::Agent(i) => format!("agent-{i}"),
            Target::Journalist(i) => format!("journalist-{i}"),
            Target::Referee(i) => format!("referee-{i}"),
            Target::Club(i) => format!("club-{i}"),
            Target::Sponsor(i) => format!("sponsor-{i}"),
        }
    }

    /// A club or a company: pictures of things, not of a person.
    pub fn is_club(self) -> bool {
        matches!(self, Target::Club(_) | Target::Sponsor(_))
    }

    pub fn from_who(w: Who) -> Target {
        match w {
            Who::User => Target::User,
            Who::Player(i) | Who::Guardian(i) => Target::Player(i),
            Who::Staff(i) => Target::Staff(i),
            Who::Owner(i) => Target::Owner(i),
            Who::Agent(i) => Target::Agent(i),
            Who::Journalist(i) => Target::Journalist(i),
            Who::Referee(i) => Target::Referee(i),
        }
    }
}

/// A kind of picture the studio can make, with its frame size.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Preset {
    pub key: String,
    pub label: String,
    pub hint: String,
    /// Icon name for the UI.
    pub icon: &'static str,
    pub width: u32,
    pub height: u32,
    /// The slot a new picture of this kind fills when it is the first one,
    /// such as "face" for a portrait or "crest" for a crest.
    pub slot: String,
}

fn preset(key: &str, label: &str, hint: &str, icon: &'static str, (width, height): (u32, u32), slot: &str) -> Preset {
    Preset { key: key.into(), label: label.into(), hint: hint.into(), icon, width, height, slot: slot.into() }
}

const TALL: (u32, u32) = (832, 1024);
const SQUARE: (u32, u32) = (1024, 1024);
const WIDE: (u32, u32) = (1344, 768);

/// Slots a person's pictures can fill.
pub const PERSON_SLOTS: [(&str, &str); 2] = [("face", "Profile picture"), ("banner", "Profile background")];

/// The kinds of picture for a target, in the order the studio shows them.
pub fn presets(target: Target) -> Vec<Preset> {
    match target {
        Target::Player(_) => vec![
            preset("portrait", "Portrait", "Head and shoulders in the club's colours, for the profile.", "portrait", TALL, "face"),
            preset("action", "Action", "Full flight on the pitch, in the moment that suits their position.", "action", WIDE, "banner"),
            preset("celebration", "Celebration", "Wheeling away after a goal, the crowd on its feet behind.", "celebration", WIDE, "banner"),
            preset("pose", "Photo shoot", "Arms folded in the new kit, like an official squad photo.", "pose", TALL, "face"),
            preset("signing", "Signing day", "Holding up the club shirt and scarf at the stadium.", "celebration", WIDE, "banner"),
            preset("training", "Training pitch", "Putting the work in on the training ground in club training wear.", "action", WIDE, "banner"),
            preset("background", "Background", "A wide, moody banner for the top of the profile.", "background", WIDE, "banner"),
        ],
        Target::Staff(_) => vec![
            preset("portrait", "Portrait", "Head and shoulders in the club jacket.", "portrait", TALL, "face"),
            preset("touchline", "Touchline", "Shouting instructions from the technical area.", "action", WIDE, "banner"),
            preset("press", "Press room", "At the press conference table, cameras flashing.", "press", WIDE, "banner"),
            preset("background", "Background", "A wide banner for the top of the profile.", "background", WIDE, "banner"),
        ],
        Target::Owner(_) | Target::User => vec![
            preset("portrait", "Portrait", "A sharp head and shoulders portrait.", "portrait", TALL, "face"),
            preset("boardroom", "Boardroom", "At the head of the boardroom table.", "press", WIDE, "banner"),
            preset("directors_box", "Directors' box", "Watching from the directors' box on match day.", "action", WIDE, "banner"),
            preset("background", "Background", "A wide banner for the top of the profile.", "background", WIDE, "banner"),
        ],
        Target::Agent(_) | Target::Journalist(_) | Target::Referee(_) => vec![
            preset("portrait", "Portrait", "A head and shoulders portrait.", "portrait", TALL, "face"),
            preset("at_work", "At work", "Doing the job, in their natural setting.", "action", WIDE, "banner"),
            preset("background", "Background", "A wide banner for the top of the profile.", "background", WIDE, "banner"),
        ],
        Target::Club(_) => {
            let mut v = vec![
                preset("crest", "Crest", "The club badge, clean on a plain background.", "crest", SQUARE, "crest"),
                preset("logo", "Logo", "A wordmark with the club's name for banners and kits.", "logo", WIDE, "logo"),
                preset("kit_home", "Home kit", "The home shirt, front on, as if on a shop page.", "kit", SQUARE, "kit_home"),
                preset("kit_away", "Away kit", "The away shirt, front on.", "kit", SQUARE, "kit_away"),
                preset("kit_third", "Third kit", "A bold third shirt.", "kit", SQUARE, "kit_third"),
                preset("kit_keeper", "Goalkeeper kit", "The goalkeeper's shirt.", "kit", SQUARE, "kit_keeper"),
                preset("training_top", "Training top", "The training top, with the training wear sponsor.", "kit", SQUARE, "training_top"),
                preset("stadium", "Stadium", "The ground from outside, on a match day.", "stadium", WIDE, "stadium"),
                preset("stadium_inside", "Inside the stadium", "The stands and the pitch under the floodlights.", "stadium", WIDE, "stadium_inside"),
                preset("matchday_poster", "Matchday poster", "A dramatic matchday graphic in club colours.", "sparkle", TALL, "matchday_poster"),
            ];
            for k in FacilityKind::ALL {
                if matches!(k, FacilityKind::Stadium) {
                    continue;
                }
                let key = facility_key(k);
                v.push(preset(&key, k.name(), "A picture for this facility.", "facility", WIDE, &key));
            }
            v
        }
        Target::Sponsor(_) => vec![preset("logo", "Logo", "The company's logo, clean on a plain white background.", "logo", SQUARE, "logo")],
    }
}

fn facility_key(k: FacilityKind) -> String {
    let raw = serde_json::to_value(k).ok().and_then(|v| v.as_str().map(str::to_string)).unwrap_or_default();
    format!("facility_{raw}")
}

/// The slots a target's gallery can fill, with labels.
pub fn slots(target: Target) -> Vec<(String, String)> {
    if target.is_club() {
        presets(target).into_iter().map(|p| (p.slot, p.label)).collect()
    } else {
        PERSON_SLOTS.iter().map(|(k, l)| (k.to_string(), l.to_string())).collect()
    }
}

/// An art style the player can pick.
#[derive(Debug, Clone, Copy, Serialize, PartialEq)]
pub struct Style {
    pub key: &'static str,
    pub label: &'static str,
    pub words: &'static str,
}

pub const STYLES: [Style; 6] = [
    Style {
        key: "photo",
        label: "Photo",
        words: "professional sports photography, sharp focus, 85mm lens, natural skin texture, realistic lighting, high detail",
    },
    Style {
        key: "editorial",
        label: "Editorial",
        words: "magazine cover photography, dramatic rim lighting, deep shadows, cinematic colour grade, high detail",
    },
    Style { key: "card", label: "Trading card", words: "clean digital painting, sports trading card look, bold colours, crisp edges" },
    Style { key: "painted", label: "Oil painting", words: "oil painting on canvas, visible brush strokes, rich warm colours, classical portrait" },
    Style { key: "comic", label: "Comic", words: "comic book art, bold ink lines, flat vivid colours, halftone shading" },
    Style { key: "retro", label: "Retro", words: "1980s football sticker album style, faded film colours, slight grain, vintage print" },
];

pub fn style(key: &str) -> &'static Style {
    STYLES.iter().find(|s| s.key == key).unwrap_or(&STYLES[0])
}

pub const NEGATIVE: &str = "watermark, signature, text artefacts, extra limbs, extra fingers, deformed hands, distorted face, blurry, lowres, cropped head, \
     duplicate person, nsfw";

pub const GRAPHIC_NEGATIVE: &str = "watermark, photographic background, mockup, 3d render, blurry, lowres, messy edges, misspelled text, nsfw";

pub const SCENE_NEGATIVE: &str = "watermark, signature, text artefacts, blurry, lowres, distorted perspective, nsfw";

/// A finished prompt for one picture.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Prompt {
    pub prompt: String,
    pub negative: String,
    pub width: u32,
    pub height: u32,
    pub seed: u32,
}

struct Look {
    words: String,
    seed: u64,
    club: Option<Id>,
    role: String,
    is_board: bool,
    position: Option<Position>,
}

fn today(world: &World) -> crate::date::Date {
    world.meta.current_date.unwrap_or(world.meta.start_date)
}

/// What a person looks like, in words, from the database only.
fn look(world: &World, career: Option<&Career>, target: Target) -> Option<Look> {
    let today = today(world);
    let from = |a: &crate::model::Appearance, age: u32, noun: &str| {
        format!(
            "a {age}-year-old {noun}, {}, {}, {}, {} cm tall{}",
            skin_words(a.skin_tone),
            hair_words(&a.hair_colour, &a.hair_style),
            build_words(a.build),
            a.height_cm,
            dna_words(&a.dna).replace(" Details:", ",").trim_end_matches('.'),
        )
    };
    let plain = |p: &crate::model::Person, noun: &str| {
        let nation = world.nation_name(&p.nationality);
        let from_place = if nation.is_empty() { String::new() } else { format!(" from {nation}") };
        format!("a {}-year-old {noun}{from_place}", p.birth_date.age_on(today))
    };
    Some(match target {
        Target::Player(i) => {
            let p = world.player(i)?;
            Look {
                words: from(&p.appearance, p.person.birth_date.age_on(today), "male professional footballer"),
                seed: p.appearance.face_seed,
                club: p.club_id,
                role: "footballer".into(),
                is_board: false,
                position: Some(p.position),
            }
        }
        Target::Staff(i) => {
            let s = world.staff.iter().find(|s| s.id == i)?;
            let is_board = s.role.is_board();
            let noun = if is_board { "football club executive" } else { "football coach" };
            Look {
                words: from(&s.appearance, s.person.birth_date.age_on(today), noun),
                seed: s.appearance.face_seed,
                club: s.club_id,
                role: s.role.title().to_lowercase(),
                is_board,
                position: None,
            }
        }
        Target::Owner(i) => {
            let o = world.owner(i)?;
            Look {
                words: from(&o.appearance, o.person.birth_date.age_on(today), "businessperson"),
                seed: o.appearance.face_seed,
                club: world.clubs.iter().find(|c| c.owner_id == i).map(|c| c.id),
                role: "club owner".into(),
                is_board: true,
                position: None,
            }
        }
        Target::Agent(i) => {
            let a = world.agents.iter().find(|a| a.id == i)?;
            Look { words: plain(&a.person, "football agent"), seed: hash_str(&target.key()), club: None, role: "football agent".into(), is_board: false, position: None }
        }
        Target::Journalist(i) => {
            let j = world.journalists.iter().find(|j| j.id == i)?;
            Look { words: plain(&j.person, "sports journalist"), seed: hash_str(&target.key()), club: None, role: "sports journalist".into(), is_board: false, position: None }
        }
        Target::Referee(i) => {
            let r = world.referees.iter().find(|r| r.id == i)?;
            Look { words: plain(&r.person, "football referee"), seed: hash_str(&target.key()), club: None, role: "football referee".into(), is_board: false, position: None }
        }
        Target::User => {
            let c = career?;
            Look {
                words: match c.profile.look.appearance() {
                    Some(a) => {
                        let noun = match c.profile.gender {
                            crate::career::profile::Gender::Male => "man who runs a football club",
                            crate::career::profile::Gender::Female => "woman who runs a football club",
                            _ => "football club boss",
                        };
                        from(&a, c.profile.birth_date.map_or(45, |b| b.age_on(today)), noun)
                    }
                    None => "a confident football executive in their forties".into(),
                },
                seed: hash_str(&format!("user-{}", c.club_id)),
                club: Some(c.club_id),
                role: "football club boss".into(),
                is_board: true,
                position: None,
            }
        }
        Target::Club(_) | Target::Sponsor(_) => return None,
    })
}

/// The club's plain colours in words (without shirt patterns), for scarves, stands and walls.
fn club_colours_words(world: &World, club: Option<Id>) -> Option<String> {
    let c = world.club(club?)?;
    let a = colour_words(&c.home_kit.primary);
    let b = colour_words(&c.home_kit.secondary);
    Some(if a == b { a.to_string() } else { format!("{a} and {b}") })
}

/// The club's kit in words, such as "red and white vertically striped".
fn kit_words(world: &World, club: Option<Id>, away: bool) -> Option<String> {
    let c = world.club(club?)?;
    Some(words_of_kit(if away { &c.away_kit } else { &c.home_kit }))
}

/// A kit in words, such as "red and white vertically striped".
fn words_of_kit(k: &crate::model::Kit) -> String {
    use crate::model::{Collar, KitPattern as P};
    let pattern = match k.pattern {
        P::Plain => "",
        P::Stripes => " vertically striped",
        P::Hoops => " hooped",
        P::Halves => " halved",
        P::Sash => " sashed",
        P::Chevron => " chevron",
        P::Pinstripes => " pinstriped",
        P::ContrastSleeves => " contrast-sleeved",
        P::WideStripes => " broadly striped",
        P::CentreStripe => " single-stripe",
        P::ChestBand => " chest-banded",
        P::Quarters => " quartered",
        P::Checks => " checked",
        P::Diamonds => " diamond-patterned",
        P::Diagonals => " diagonally striped",
        P::Zigzag => " zigzag-patterned",
        P::Yoke => " contrast-shouldered",
        P::Fade => " colour-fading",
    };
    let d = &k.details;
    let a = colour_words(&k.primary);
    let b = colour_words(k.colour(&d.pattern_colour, &k.secondary).unwrap_or(&k.secondary));
    let mut words = if a == b { format!("{a}{pattern}") } else { format!("{a} and {b}{pattern}") };
    // Only what makes this kit unlike others: a usual one reads as it always did.
    if let Some(sleeves) = k.colour(&d.sleeves, "").filter(|c| !c.is_empty()) {
        words.push_str(&format!(" {}-sleeved", colour_words(sleeves)));
    }
    if let Some(sides) = k.colour(&d.sides, "").filter(|c| !c.is_empty()) {
        words.push_str(&format!(" {}-sided", colour_words(sides)));
    }
    words.push_str(match d.collar {
        Collar::Crew => "",
        Collar::VNeck | Collar::VInsert => " v-necked",
        Collar::Polo => " polo-collared",
        Collar::Stand => " stand-up-collared",
    });
    words
}

/// The whole kit in words, shorts and socks too.
fn full_kit_words(k: &crate::model::Kit) -> String {
    format!("{} shirt, {} shorts and {} socks", words_of_kit(k), colour_words(k.shorts_colour()), colour_words(k.socks_colour()))
}

/// A stadium's size in words an image model can draw (it ignores numbers).
pub fn capacity_words(capacity: u32) -> &'static str {
    match capacity {
        0..=3_000 => "a small non-league ground with one small covered stand, a few rows of terracing behind the goals and a low fence around the pitch",
        3_001..=8_000 => "a compact lower-league ground with two small covered stands and open terraces at each end",
        8_001..=18_000 => "a modest single-tier stadium with four separate covered stands",
        18_001..=35_000 => "a medium-sized all-seater stadium with single-tier stands on all four sides and a roof over each",
        35_001..=55_000 => "a big two-tier all-seater stadium with a continuous roof and corporate boxes",
        _ => "a huge three-tier modern arena bowl, stands rising steeply on every side under a sweeping roof",
    }
}

/// A company's logo colours in words.
fn sponsor_colours(s: &crate::career::commercial::Sponsor) -> String {
    match s.colours.as_slice() {
        [a, b, ..] => format!("{} and {}", colour_words(a), colour_words(b)),
        [a] => colour_words(a).to_string(),
        [] => "bold brand colours".into(),
    }
}

/// The company in a slot for a club today, if any.
pub fn sponsor_in(world: &World, career: Option<&Career>, club: Id, slot: crate::career::commercial::Slot) -> Option<crate::career::commercial::Sponsor> {
    let c = career?;
    crate::career::commercial::sponsor_of(world, c, club, slot, today(world)).and_then(|id| c.commercial.sponsor(id)).cloned()
}

/// A facility's level and condition in words, from Club > Facilities (the
/// career's own club only; other clubs get a neutral description).
fn facility_words(world: &World, career: Option<&Career>, club: Id, key: &str) -> String {
    let _ = world;
    let f = career.filter(|c| c.facilities.club_id == club).and_then(|c| c.facilities.items.values().find(|f| facility_key(f.kind) == key));
    let Some(f) = f else { return "clean and well kept".into() };
    if f.level == 0 {
        return "an empty, unused space waiting to be built".into();
    }
    let level = match f.level {
        1 => "basic and small, simple old equipment",
        2 => "adequate, functional equipment that has seen some use",
        3 => "good, modern equipment",
        4 => "excellent, state-of-the-art equipment",
        _ => "elite, world-class, cutting-edge equipment and design",
    };
    let state = match f.condition {
        x if x >= 85.0 => "spotless and freshly kept",
        x if x >= 65.0 => "in good order",
        x if x >= 45.0 => "showing wear, scuffed floors and tired paint",
        x if x >= 25.0 => "in poor repair, peeling paint, broken fittings",
        _ => "falling apart, damp, cracked and broken",
    };
    format!("{level}, {state}")
}

/// The club's shirt sponsor today, if the career knows one.
pub fn shirt_sponsor(world: &World, career: Option<&Career>, club: Id) -> Option<String> {
    let c = career?;
    crate::career::commercial::sponsor_of(world, c, club, crate::career::commercial::Slot::ShirtFront, today(world))
        .and_then(|id| c.commercial.sponsor(id))
        .map(|s| s.name.clone())
}

fn action_for(position: Option<Position>) -> &'static str {
    match position {
        Some(Position::GK) => "a full-stretch diving save, gloves at the ball, body horizontal in the air",
        Some(Position::CB | Position::LB | Position::RB) => "a committed sliding tackle, grass spraying, eyes locked on the ball",
        Some(Position::DM | Position::CM) => "striding forward with the ball at his feet, head up, picking a pass",
        Some(Position::AM | Position::LW | Position::RW) => "dribbling past a defender at full speed, the ball glued to his boot",
        Some(Position::ST) | None => "striking the ball with full power, body leaning over it, the net bulging behind",
    }
}

/// Regional stadium architectural character based on club nation code.
fn stadium_arch_words(nation: &str) -> &'static str {
    match nation.to_uppercase().as_str() {
        "ENG" | "SCO" | "WAL" | "NIR" | "IRL" => "traditional British ground with tight pitchside stands, brick facades and cantilevered steel roofs",
        "ESP" | "ITA" | "POR" | "GRE" | "TUR" => "Mediterranean concrete bowl tiers baked in warm air, steep terraces and dramatic floodlight pylons",
        "GER" | "AUT" | "SUI" | "NED" | "BEL" | "DEN" | "SWE" | "NOR" => "modern European stadium with clean glass-and-steel facade, steep safe-standing end and sleek overhanging roof",
        "FRA" => "sleek contemporary French arena with sweeping roof curves and vibrant flags",
        "BRA" | "ARG" | "COL" | "URU" | "CHI" => "passionate South American cauldron with steep open concrete tiers, hanging banners and towering floodlights",
        "JPN" | "KOR" => "crisp modern East Asian stadium with sculptural roof arches and immaculate pitch surrounds",
        "USA" | "CAN" | "MEX" => "modern soccer-specific stadium with open concourses, bold supporters' terrace and bright LED fascia",
        _ => "authentic professional football stadium architecture with floodlight towers and colourful supporters' flags",
    }
}

/// The prompt for a new picture of `kind` for `target`.
pub fn prompt(world: &World, career: Option<&Career>, target: Target, kind: &str, style_key: &str, extra: &str, variation: u32) -> Option<Prompt> {
    let p = presets(target).into_iter().find(|p| p.key == kind)?;
    let style = style(style_key);
    let extra = extra.trim();
    let extra = if extra.is_empty() { String::new() } else { format!(" {extra}.") };
    let text = match target {
        Target::Sponsor(id) => {
            let s = career?.commercial.sponsor(id)?;
            let idea = if s.logo.is_empty() { "a simple bold symbol".to_string() } else { s.logo.clone() };
            format!(
                "A clean professional corporate logo for \"{}\", a {} company: {idea}, with the wordmark \"{}\" in bold modern lettering, in {}. \
                 Flat vector logo, centred, plain white background, crisp edges, no mockup.",
                s.name,
                s.industry.to_lowercase(),
                s.name,
                sponsor_colours(s)
            )
        }
        Target::Club(id) => {
            let c = world.club(id)?;
            let kit = kit_words(world, Some(id), false).unwrap_or_else(|| "club colours".into());
            let colours = club_colours_words(world, Some(id)).unwrap_or_else(|| "club colours".into());
            let away = kit_words(world, Some(id), true).unwrap_or_else(|| "contrasting colours".into());
            let stadium = world.stadium(c.stadium_id);
            let arch = stadium_arch_words(&c.nation);
            let sponsor = shirt_sponsor(world, career, id).map(|s| format!(" with the sponsor name \"{s}\" across the chest")).unwrap_or_default();
            use crate::career::commercial::Slot as S;
            let maker = sponsor_in(world, career, id, S::KitSupplier).map(|s| format!(", made by {}", s.name)).unwrap_or_default();
            let third = full_kit_words(&crate::career::kit_design::third(c));
            let keeper = full_kit_words(&crate::career::kit_design::keeper(c));
            let naming = sponsor_in(world, career, id, S::StadiumNaming);
            match kind {
                "crest" => format!(
                    "A modern football club crest for {}, a club nicknamed \"{}\" from {}, founded {}, in {colours}. Flat vector badge, centred, plain white \
                     background, crisp edges, heraldic symbol, the text \"{}\" on a ribbon.",
                    c.name, c.nickname, c.town, c.founded, c.short_name
                ),
                "logo" => format!(
                    "A clean wordmark logo reading \"{}\" for a football club, in {colours}, bold sports typography, flat vector, plain background.",
                    c.name
                ),
                "kit_home" => format!(
                    "A {kit} football home shirt for {}{maker}, front view, product photo on a plain studio background, the club badge on the chest{sponsor}.",
                    c.name
                ),
                "kit_away" => format!(
                    "A {away} football away shirt for {}{maker}, front view, product photo on a plain studio background, the club badge on the chest{sponsor}.",
                    c.name
                ),
                "kit_third" => format!(
                    "A third football kit for {}: {third}{maker}, front view, product photo on a plain studio background, the club badge on the chest{sponsor}.",
                    c.name
                ),
                "kit_keeper" => format!(
                    "A long-sleeved goalkeeper kit for {}: {keeper}{maker}, padded elbows, front view, product photo on a plain studio background, the club badge on the chest{sponsor}.",
                    c.name
                ),
                "training_top" => {
                    let wear = sponsor_in(world, career, id, S::TrainingWear).map(|s| format!(" with the sponsor name \"{}\" across the chest", s.name)).unwrap_or_default();
                    format!(
                        "A football club training top for {} in {colours} with contrasting panels{maker}, quarter-zip, front view, product photo on a plain studio \
                         background, the club badge on the chest{wear}.",
                        c.name
                    )
                }
                "stadium" => {
                    let cap = stadium.map(|s| s.capacity).unwrap_or(10_000);
                    let naming = naming.as_ref().map(|s| format!(" The name \"{}\" in big letters on the front of the main stand.", s.name)).unwrap_or_default();
                    format!(
                        "{}, the home football stadium of {} in {}: {}, {arch}, seen from outside on a match day, fans in {colours} scarves walking up, flags, \
                         golden hour.{naming}",
                        stadium.map(|s| s.name.as_str()).unwrap_or("The stadium"),
                        c.name,
                        c.town,
                        capacity_words(cap)
                    )
                }
                "stadium_inside" => {
                    let cap = stadium.map(|s| s.capacity).unwrap_or(10_000);
                    let crowd = if cap <= 8_000 { "a few thousand fans" } else { "stands full of fans" };
                    format!(
                        "Inside {}: {}, {arch}, {crowd} in {colours}, the pitch perfectly striped, floodlights on at dusk, wide angle from the {}.",
                        stadium.map(|s| s.name.as_str()).unwrap_or("the stadium"),
                        capacity_words(cap),
                        if cap > 18_000 { "upper tier" } else { "back of a stand" }
                    )
                }
                "matchday_poster" => format!(
                    "Dramatic matchday poster for {} at {}, {colours} stadium smoke and spotlights piercing a twilight sky, empty glowing pitch below, bold sports graphic poster composition with clean space at top for match title.",
                    c.name,
                    stadium.map(|s| s.name.as_str()).unwrap_or("their home ground")
                ),
                other => {
                    let name = other.strip_prefix("facility_").unwrap_or(other).replace('_', " ");
                    let state = facility_words(world, career, id, other);
                    let partners: Vec<String> = [S::OfficialPartner, S::KitSupplier]
                        .into_iter()
                        .filter_map(|slot| sponsor_in(world, career, id, slot))
                        .map(|s| format!("\"{}\"", s.name))
                        .collect();
                    let boards = if partners.is_empty() { String::new() } else { format!(", partner boards for {}", partners.join(" and ")) };
                    format!("The {name} of {}, a professional football club: {state}, the club crest and {colours} club branding on the walls{boards}.", c.name)
                }
            }
        }
        _ => {
            let l = look(world, career, target)?;
            let is_gk = l.position == Some(Position::GK);
            let kit = l.club.and_then(|c| world.club(c)).map(|c| {
                if is_gk {
                    words_of_kit(&crate::career::kit_design::keeper(c))
                } else {
                    words_of_kit(&c.home_kit)
                }
            });
            let plain_colours = club_colours_words(world, l.club);
            let wearing = |what: &str| kit.as_ref().map(|k| format!(", wearing a {k} {what}")).unwrap_or_default();
            let wearing_colours = |what: &str| plain_colours.as_ref().map(|k| format!(", wearing a {k} {what}")).unwrap_or_default();
            let stadium = l.club.and_then(|c| world.club(c)).and_then(|c| world.stadium(c.stadium_id)).map(|s| s.name.clone());
            let ground = stadium.map(|s| format!(" at {s}")).unwrap_or_default();
            let who = l.words;
            let role_clause = if l.role.contains("coach") && !l.is_board { String::new() } else { format!(", a {}", l.role) };
            let gk_gloves = if is_gk { ", wearing goalkeeper gloves" } else { "" };
            match kind {
                "portrait" => match target {
                    Target::Player(_) => format!(
                        "Head and shoulders portrait of {who}{}, facing the camera, confident look, plain studio backdrop.",
                        wearing(if is_gk { "long-sleeved goalkeeper shirt" } else { "football shirt" })
                    ),
                    Target::Staff(_) if l.is_board => {
                        format!("Head and shoulders portrait of {who}{role_clause}, in a tailored dark suit, facing the camera, plain studio backdrop.")
                    }
                    Target::Staff(_) => format!("Head and shoulders portrait of {who}{role_clause}{}, facing the camera, plain studio backdrop.", wearing_colours("club jacket")),
                    Target::Referee(_) => format!("Head and shoulders portrait of {who}, wearing a black referee shirt, plain studio backdrop."),
                    _ => format!("Head and shoulders portrait of {who}, a {}, in smart clothes, facing the camera, plain studio backdrop.", l.role),
                },
                "action" => format!(
                    "Wide action shot of {who}{}, {}{ground}, packed stands blurred behind, motion blur, dramatic floodlights.",
                    wearing(if is_gk { "goalkeeper kit" } else { "football kit" }),
                    action_for(l.position)
                ),
                "celebration" => format!(
                    "Wide shot of {who}{} celebrating a goal, arms spread, screaming with joy, teammates running in, a roaring crowd behind{ground}.",
                    wearing(if is_gk { "goalkeeper kit" } else { "football kit" })
                ),
                "pose" => format!(
                    "Official squad photo of {who}{}{gk_gloves}, arms folded, slight smile, three-quarter body, clean gradient backdrop in the club colours.",
                    wearing(if is_gk { "goalkeeper kit" } else { "football kit" })
                ),
                "signing" => format!(
                    "Official club signing day photo of {who}{}, smiling proudly and holding up a {} scarf on the touchline{ground}, empty seats and pitch behind, crisp daylight.",
                    wearing(if is_gk { "goalkeeper shirt" } else { "football shirt" }),
                    plain_colours.clone().unwrap_or_else(|| "club".into())
                ),
                "training" => format!(
                    "Wide candid shot of {who}{} running drills with a football on a lush green training pitch, cones and training facility in the background, crisp morning light.",
                    wearing_colours("training top")
                ),
                "touchline" => format!("Wide shot of {who}{role_clause}{}, shouting instructions from the technical area{ground}, pointing, match under the floodlights.", wearing_colours("club jacket")),
                "press" => format!("Wide shot of {who}{role_clause}, speaking at a press conference table with microphones, sponsor boards behind, camera flashes."),
                "boardroom" => format!("Wide shot of {who}{role_clause}, seated at the head of a polished boardroom table, club trophies in a cabinet behind."),
                "directors_box" => format!("Wide shot of {who}{role_clause}, watching intently from the directors' box{ground} on match day, crowd below."),
                "at_work" => match target {
                    Target::Journalist(_) => format!("Wide shot of {who} in the press box with a laptop and notebook, the pitch below."),
                    Target::Referee(_) => format!("Wide shot of {who} in a black referee kit, showing a yellow card on a football pitch, crowd behind."),
                    _ => format!("Wide shot of {who} on the phone in a glass office overlooking a football training ground."),
                },
                _ => format!(
                    "Wide atmospheric banner{ground}, an empty football stadium at dusk, floodlights glowing, {} colours in the stands, no people, room for text.",
                    plain_colours.unwrap_or_else(|| "team".into())
                ),
            }
        }
    };
    let seed_base = match target {
        Target::Club(_) | Target::Sponsor(_) => hash_str(&format!("{}-{kind}", target.key())),
        _ => look(world, career, target).map(|l| l.seed).unwrap_or(0),
    };
    let seed = ((seed_base ^ (seed_base >> 32)) as u32).wrapping_add(variation.wrapping_mul(7919));
    let is_flat_graphic = matches!(target, Target::Sponsor(_)) || (matches!(target, Target::Club(_)) && matches!(kind, "crest" | "logo"));
    let is_scene = matches!(target, Target::Club(_)) && !is_flat_graphic || kind == "background";
    let negative = if is_flat_graphic {
        GRAPHIC_NEGATIVE
    } else if is_scene {
        SCENE_NEGATIVE
    } else {
        NEGATIVE
    };
    // Flat vector badges/logos should not receive camera-lens / skin-texture photo cues.
    let final_prompt = if is_flat_graphic && style.key == "photo" {
        format!("{text}{extra}")
    } else {
        format!("{text}{extra} {}.", style.words)
    };
    Some(Prompt { prompt: final_prompt, negative: negative.into(), width: p.width, height: p.height, seed })
}

/// Kickfeed photo kinds that start from the scene, not a studio shot:
/// `candid` (off the pitch, in their own clothes), `candid_kit` (at a match,
/// in the club's kit) and `candid_training` (in club training wear).
pub fn is_candid(kind: &str) -> bool {
    matches!(kind, "candid" | "candid_kit" | "candid_training")
}

/// Medium shot, a little wider than tall: room for a pose and a place.
const CANDID: (u32, u32) = (1152, 896);

/// A social media photo built from the scene first. Models give the most
/// weight to the start of a prompt, so the place, the action and the
/// framing lead, and the person and their clothes follow; nothing pins the
/// pose to the camera or the outfit to a match shirt in a living room.
pub fn candid_prompt(world: &World, career: Option<&Career>, target: Target, kind: &str, scene: &str, variation: u32) -> Option<Prompt> {
    let l = look(world, career, target)?;
    let is_gk = l.position == Some(Position::GK);
    let player = matches!(target, Target::Player(_));
    let kit = l.club.and_then(|c| world.club(c)).map(|c| if is_gk { words_of_kit(&crate::career::kit_design::keeper(c)) } else { words_of_kit(&c.home_kit) });
    let colours = club_colours_words(world, l.club);
    let in_colours = |what: &str| colours.as_ref().map(|k| format!("wearing a {k} {what}")).unwrap_or_else(|| format!("wearing a club {what}"));
    let outfit = match kind {
        "candid_kit" if player => {
            kit.as_ref().map(|k| format!("wearing a {k} {}", if is_gk { "goalkeeper kit" } else { "football kit" })).unwrap_or_else(|| "in football kit".into())
        }
        "candid_kit" => in_colours("club jacket"),
        "candid_training" if player => in_colours("training top"),
        "candid_training" => in_colours("club tracksuit"),
        _ if player => "in their own casual clothes, not football kit".into(),
        _ if l.is_board => "in smart clothes".into(),
        _ => "in smart casual clothes".into(),
    };
    let scene = scene.trim().trim_end_matches('.');
    let mut chars = scene.chars();
    let scene = chars.next().map(|c| c.to_uppercase().collect::<String>() + chars.as_str()).unwrap_or_default();
    let who = l.words;
    let style = style("photo");
    let text = format!(
        "{scene}. Candid medium shot of {who}, {outfit}, caught naturally in the moment, a relaxed natural pose, not posing for the camera and not a studio portrait. {}.",
        style.words
    );
    let seed = ((l.seed ^ (l.seed >> 32)) as u32).wrapping_add(variation.wrapping_mul(7919));
    Some(Prompt { prompt: text, negative: format!("{NEGATIVE}, studio backdrop, plain background, passport photo"), width: CANDID.0, height: CANDID.1, seed })
}

// --------------------------------------------------------------- brand

/// Where a logo goes: on a kit the game draws, or in a scene.
#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Place {
    /// The club crest, on the wearer's left chest.
    Crest,
    /// The kit maker's logo, on the wearer's right chest.
    Maker,
    /// The main sponsor, across the middle of the chest.
    Chest,
    /// The sleeve sponsor, on the wearer's left sleeve.
    Sleeve,
    /// In a scene: on the stadium's front, on boards or walls.
    Scene,
}

/// One logo a picture should carry: whose picture (a club's crest or a
/// company's logo), which slot of theirs, and the name for words.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct BrandPart {
    pub place: Place,
    pub target: Target,
    pub slot: &'static str,
    pub name: String,
}

fn sponsor_part(world: &World, career: Option<&Career>, club: Id, slot: crate::career::commercial::Slot, place: Place) -> Option<BrandPart> {
    sponsor_in(world, career, club, slot).map(|s| BrandPart { place, target: Target::Sponsor(s.id), slot: "logo", name: s.name })
}

/// The kit kinds the game draws itself and the AI only makes real: the
/// kit, and the crest and logos that go on it.
pub fn kit_plan(world: &World, career: Option<&Career>, club: Id, kind: &str) -> Option<(crate::model::Kit, Vec<BrandPart>)> {
    use crate::career::commercial::Slot as S;
    let c = world.club(club)?;
    let (kit, chest) = match kind {
        "kit_home" => (c.home_kit.clone(), S::ShirtFront),
        "kit_away" => (c.away_kit.clone(), S::ShirtFront),
        "kit_third" => (crate::career::kit_design::third(c), S::ShirtFront),
        "kit_keeper" => (crate::career::kit_design::keeper(c), S::ShirtFront),
        "training_top" => {
            let mut k = crate::model::Kit::new(c.home_kit.primary.clone(), c.home_kit.secondary.clone(), crate::model::KitPattern::ContrastSleeves);
            k.shorts = c.home_kit.secondary.clone();
            (k, S::TrainingWear)
        }
        _ => return None,
    };
    let mut parts = vec![BrandPart { place: Place::Crest, target: Target::Club(club), slot: "crest", name: format!("{} crest", c.name) }];
    parts.extend(sponsor_part(world, career, club, S::KitSupplier, Place::Maker));
    parts.extend(sponsor_part(world, career, club, chest, Place::Chest));
    if kind != "training_top" {
        parts.extend(sponsor_part(world, career, club, S::ShirtSleeve, Place::Sleeve));
    }
    Some((kit, parts))
}

/// Logos that belong in a club scene: the stadium's naming-rights sponsor
/// on the ground, the crest and the official partner in the facilities.
pub fn scene_logos(world: &World, career: Option<&Career>, club: Id, kind: &str) -> Vec<BrandPart> {
    use crate::career::commercial::Slot as S;
    let Some(c) = world.club(club) else { return Vec::new() };
    let crest = BrandPart { place: Place::Scene, target: Target::Club(club), slot: "crest", name: format!("the {} crest", c.name) };
    match kind {
        "stadium" | "stadium_inside" => {
            let mut v: Vec<BrandPart> = sponsor_part(world, career, club, S::StadiumNaming, Place::Scene).into_iter().collect();
            v.push(crest);
            v
        }
        k if k.starts_with("facility_") => {
            let mut v = vec![crest];
            v.extend(sponsor_part(world, career, club, S::OfficialPartner, Place::Scene));
            v
        }
        _ => Vec::new(),
    }
}

/// The club's brand, in the order the studio guides the player through it:
/// the crest first, then the logos that go on the kits, then the others.
/// Each step's part is None when the club has no sponsor in that slot.
pub fn brand_steps(world: &World, career: Option<&Career>, club: Id) -> Vec<(&'static str, Option<BrandPart>)> {
    use crate::career::commercial::Slot as S;
    let Some(c) = world.club(club) else { return Vec::new() };
    let crest = BrandPart { place: Place::Crest, target: Target::Club(club), slot: "crest", name: format!("{} crest", c.name) };
    let mut v = vec![("Club crest", Some(crest))];
    for (label, slot, place) in [
        ("Kit supplier logo", S::KitSupplier, Place::Maker),
        ("Shirt sponsor logo", S::ShirtFront, Place::Chest),
        ("Sleeve sponsor logo", S::ShirtSleeve, Place::Sleeve),
        ("Training wear sponsor logo", S::TrainingWear, Place::Chest),
        ("Stadium naming rights logo", S::StadiumNaming, Place::Scene),
        ("Official partner logo", S::OfficialPartner, Place::Scene),
    ] {
        v.push((label, sponsor_part(world, career, club, slot, place)));
    }
    v
}

/// The edit-model instruction that turns the game's flat kit drawing
/// (picture 1) into a product photo. `missing` are sponsors with no logo
/// picture yet, whose names should be printed instead.
pub fn kit_photo_prompt(kind: &str, missing: &[&BrandPart]) -> String {
    let what = match kind {
        "training_top" => "football training top",
        "kit_keeper" => "long-sleeved football goalkeeper shirt with ribbed cuffs",
        _ => "football shirt",
    };
    let mut text = format!(
        "Picture 1 is a flat design of a {what}. Turn it into a realistic product photo of exactly this {what}: front view, on a plain light grey studio \
         background, natural fabric folds, stitching and a soft sheen. Keep the colours, the pattern, the collar and every badge and logo exactly where they are \
         and exactly as drawn, printed or embroidered on the fabric. Do not add any other logos or text."
    );
    for p in missing {
        let at = match p.place {
            Place::Chest => "across the middle of the chest",
            Place::Maker => "small on the wearer's right chest",
            Place::Sleeve => "small on the wearer's left sleeve",
            _ => continue,
        };
        text.push_str(&format!(" Print the name \"{}\" {at}.", p.name));
    }
    text
}

/// Words that ask an engine to put logo reference pictures into a scene.
/// `first` is the reference number of the first logo.
pub fn scene_logo_words(logos: &[&BrandPart], first: usize, kind: &str) -> String {
    logos
        .iter()
        .enumerate()
        .map(|(i, p)| {
            let n = first + i;
            let at = match (kind, p.target) {
                ("stadium", Target::Sponsor(_)) => "large on the front of the main stand, as the stadium's naming-rights sponsor",
                ("stadium_inside", Target::Sponsor(_)) => "on the roof fascia of the main stand",
                (_, Target::Club(_)) if kind.starts_with("stadium") => "on the stand seats or a big banner",
                (_, Target::Club(_)) => "on the wall",
                _ => "on the sponsor boards",
            };
            format!(" Show the logo from reference picture {n} ({}) {at}, exactly as drawn.", p.name)
        })
        .collect()
}

/// The other people in a group photo, in words: "Also in the photo, with
/// them: (2) a 24-year-old male professional footballer, ...; (3) ...". The
/// numbers match the order of the face references after the main person's,
/// when the engine takes references (`refs_from` is the number of the first
/// one, or None when there are no references).
pub fn companions(world: &World, career: Option<&Career>, with: &[Target], refs_from: Option<usize>) -> String {
    let mut parts = Vec::new();
    let mut ref_idx = 0usize;
    for t in with {
        let Some(l) = look(world, career, *t) else { continue };
        let kit = kit_words(world, l.club, false).filter(|_| l.position.is_some()).map(|k| format!(", in a {k} club top")).unwrap_or_default();
        let r = refs_from.map(|n| format!(" (the person in reference photo {})", n + ref_idx)).unwrap_or_default();
        ref_idx += 1;
        parts.push(format!("{}{r}{kit}", l.words));
    }
    if parts.is_empty() {
        return String::new();
    }
    format!(" Also in the photo, together with them: {}. Everyone in the photo is a different person.", parts.join("; "))
}

/// A ready-made edit: what it does and which pictures it needs beside the
/// source picture.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Recipe {
    pub key: &'static str,
    pub label: &'static str,
    pub hint: &'static str,
    pub icon: &'static str,
    /// Extra pictures the UI should send along, in order: "kit_home",
    /// "kit_away", "kit_third", "kit_keeper", "training_top", "crest".
    pub refs: Vec<&'static str>,
}

/// The edits on offer for a target.
pub fn recipes(target: Target) -> Vec<Recipe> {
    let r = |key, label, hint, icon, refs: &[&'static str]| Recipe { key, label, hint, icon, refs: refs.to_vec() };
    let mut v = Vec::new();
    if matches!(target, Target::Sponsor(_)) {
        v.push(r("restyle", "Restyle", "Keep the design, change the look: cleaner, bolder or vintage.", "sparkle", &[]));
        v.push(r("remove_bg", "Clean white backdrop", "Isolate the logo cleanly on a pure white background.", "background", &[]));
        v.push(r("free", "Free edit", "Describe any change in your own words.", "wand", &[]));
        return v;
    }
    if target.is_club() {
        v.push(r("restyle", "Restyle", "Keep the design, change the look: cleaner, bolder or vintage.", "sparkle", &[]));
        v.push(r("night", "Night match", "Floodlights, dusk sky, the stands lit up.", "night", &[]));
        v.push(r("remove_bg", "Clean studio backdrop", "Isolate the crest or shirt cleanly on a plain studio background.", "background", &[]));
        v.push(r("free", "Free edit", "Describe any change in your own words.", "wand", &[]));
        return v;
    }
    v.push(r("kit_home", "Club home kit", "Dress them in your club's home shirt, with the crest and shirt sponsor.", "kit", &["kit_home", "crest"]));
    v.push(r("kit_away", "Club away kit", "The same, in the away shirt.", "kit", &["kit_away", "crest"]));
    v.push(r("kit_third", "Club third kit", "Dress them in the club's third kit.", "kit", &["kit_third", "crest"]));
    v.push(r("kit_keeper", "Goalkeeper kit", "Dress them in the club's long-sleeved goalkeeper shirt.", "kit", &["kit_keeper", "crest"]));
    v.push(r("training_top", "Training top", "Put them in the club's quarter-zip training top.", "kit", &["training_top", "crest"]));
    v.push(r("suit", "Club suit", "A tailored club suit and tie with the crest on the pocket.", "suit", &["crest"]));
    v.push(r("stadium", "At the stadium", "Swap the background for your stadium on match day.", "stadium", &[]));
    v.push(r("trophy", "Lifting a trophy", "Holding a gleaming trophy aloft, confetti falling.", "trophy", &[]));
    v.push(r("remove_bg", "Clean studio backdrop", "Keep the person cleanly isolated on a plain neutral studio backdrop.", "background", &[]));
    v.push(r("to_life", "Bring the 2D face to life", "Turn the game's drawn face into a photo of the same person.", "sparkle", &[]));
    v.push(r("free", "Free edit", "Describe any change in your own words.", "wand", &[]));
    v
}

/// The instruction for an edit model. Reference pictures are numbered from
/// 1 = the source picture, then the recipe's `refs` in order.
pub fn edit_prompt(world: &World, career: Option<&Career>, target: Target, recipe: &str, extra: &str) -> Option<String> {
    let club = match target {
        Target::Club(i) => Some(i),
        _ => look(world, career, target).and_then(|l| l.club).or(career.map(|c| c.club_id)),
    };
    let c = club.and_then(|i| world.club(i));
    let name = c.map(|c| c.name.clone()).unwrap_or_else(|| "the club".into());
    let sponsor = club.and_then(|i| shirt_sponsor(world, career, i));
    let sponsor_line = sponsor.map(|s| format!(" The sponsor name \"{s}\" is printed across the front of the shirt.")).unwrap_or_default();
    let stadium = c.and_then(|c| world.stadium(c.stadium_id)).map(|s| s.name.clone()).unwrap_or_else(|| "their home stadium".into());
    let keep = " Keep the person's face, identity, skin tone, hairstyle and expression exactly the same.";
    let extra = extra.trim();
    let text = match recipe {
        "kit_home" | "kit_away" | "kit_third" => format!(
            "Dress the person in picture 1 in the {name} football shirt shown in picture 2, with the club crest from picture 3 on the wearer's left chest.{sponsor_line}{keep} Natural fabric folds and lighting."
        ),
        "kit_keeper" => format!(
            "Dress the person in picture 1 in the {name} long-sleeved goalkeeper shirt shown in picture 2, with the club crest from picture 3 on the wearer's left chest.{sponsor_line}{keep} Natural fabric folds and lighting."
        ),
        "training_top" => format!(
            "Dress the person in picture 1 in the {name} football training top shown in picture 2, with the club crest from picture 3 on the wearer's left chest.{keep} Natural fabric folds and lighting."
        ),
        "suit" => format!("Dress the person in picture 1 in a tailored dark club suit with a tie, the {name} crest from picture 2 embroidered on the breast pocket.{keep}"),
        "stadium" => format!("Replace the background of picture 1 with {stadium} on a match day, packed stands softly out of focus.{keep} Match the lighting to the new background."),
        "trophy" => format!("Show the person in picture 1 lifting a gleaming silver trophy above their head, golden confetti falling, celebrating with {name}.{keep}"),
        "remove_bg" => {
            if target.is_club() {
                "Isolate the main subject of picture 1 cleanly on a pure solid white background, crisp sharp edges, zero background clutter or shadows.".to_string()
            } else {
                format!("Keep the person in picture 1 cleanly isolated against a smooth plain neutral studio grey backdrop, soft studio lighting, crisp edges.{keep}")
            }
        }
        "to_life" => "Turn the drawn face in picture 1 into a realistic photo of the same person: same skin tone, hair colour and style, face shape and shirt colours. Studio portrait, sharp focus.".to_string(),
        "restyle" => "Redraw picture 1 with the same design and colours, but cleaner and more premium, crisp edges, professional finish.".to_string(),
        "night" => "Make picture 1 a night scene: dusk sky, floodlights on, warm glow from the stands. Keep everything else the same.".to_string(),
        "free" => {
            if extra.is_empty() {
                return None;
            }
            String::new()
        }
        _ => return None,
    };
    Some(match (text.is_empty(), extra.is_empty()) {
        (true, _) => format!("{extra}.{}", if target.is_club() { "" } else { keep }),
        (false, true) => text,
        (false, false) => format!("{text} Also: {extra}."),
    })
}

// --------------------------------------------------------------- library

/// Where a picture came from.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Source {
    Generated,
    Edited,
    Uploaded,
}

/// One picture in a gallery. The image itself is a file named after `id`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Picture {
    pub id: String,
    pub kind: String,
    pub source: Source,
    #[serde(default)]
    pub prompt: String,
    #[serde(default)]
    pub model: String,
    #[serde(default)]
    pub seed: u32,
    pub width: u32,
    pub height: u32,
    /// Seconds since 1970.
    pub created: u64,
    /// The picture this one was edited from.
    #[serde(default)]
    pub parent: Option<String>,
    /// Where the picture is centred when cropped, 0 to 100 on each axis.
    #[serde(default = "centre")]
    pub focus: (u8, u8),
    #[serde(default)]
    pub favourite: bool,
}

fn centre() -> (u8, u8) {
    (50, 35)
}

/// A target's gallery: every picture and which one fills each slot.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Library {
    pub pictures: Vec<Picture>,
    /// Slot ("face", "banner", "crest", "kit_home"...) to picture id.
    #[serde(default)]
    pub chosen: std::collections::BTreeMap<String, String>,
}

/// Most pictures one gallery keeps; the oldest unchosen, unstarred ones go first.
pub const MAX_PICTURES: usize = 48;

impl Library {
    /// Adds a picture. When its slot is empty it fills it. Returns the ids
    /// of pictures dropped to stay under [`MAX_PICTURES`].
    pub fn add(&mut self, target: Target, pic: Picture) -> Vec<String> {
        let slot = default_slot(target, &pic.kind);
        if let Some(slot) = slot {
            self.chosen.entry(slot).or_insert_with(|| pic.id.clone());
        }
        self.pictures.insert(0, pic);
        let mut dropped = Vec::new();
        while self.pictures.len() > MAX_PICTURES {
            let kept: Vec<&String> = self.chosen.values().collect();
            let Some(pos) = self.pictures.iter().rposition(|p| !p.favourite && !kept.contains(&&p.id)) else { break };
            dropped.push(self.pictures.remove(pos).id);
        }
        dropped
    }

    pub fn get(&self, id: &str) -> Option<&Picture> {
        self.pictures.iter().find(|p| p.id == id)
    }

    pub fn get_mut(&mut self, id: &str) -> Option<&mut Picture> {
        self.pictures.iter_mut().find(|p| p.id == id)
    }

    /// Puts a picture in a slot, or empties the slot with `None`.
    pub fn choose(&mut self, slot: &str, id: Option<&str>) -> Result<(), String> {
        match id {
            Some(id) if self.get(id).is_none() => Err("That picture is no longer in the gallery.".into()),
            Some(id) => {
                self.chosen.insert(slot.to_string(), id.to_string());
                Ok(())
            }
            None => {
                self.chosen.remove(slot);
                Ok(())
            }
        }
    }

    /// Removes a picture and frees any slot it filled.
    pub fn remove(&mut self, id: &str) -> bool {
        let before = self.pictures.len();
        self.pictures.retain(|p| p.id != id);
        self.chosen.retain(|_, v| v != id);
        self.pictures.len() != before
    }

    pub fn chosen(&self, slot: &str) -> Option<&Picture> {
        self.chosen.get(slot).and_then(|id| self.get(id))
    }
}

/// The slot a new picture of `kind` fills by default.
pub fn default_slot(target: Target, kind: &str) -> Option<String> {
    if kind == "upload" || kind == "edit" {
        return if target.is_club() { None } else { Some("face".into()) };
    }
    presets(target).into_iter().find(|p| p.key == kind).map(|p| p.slot)
}

/// A short, file-safe id for a new picture.
pub fn new_id(created_ms: u128, salt: &str) -> String {
    format!("{:x}{:04x}", created_ms, hash_str(salt) & 0xffff)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{generate, Pack};

    #[test]
    fn candid_feed_photos_lead_with_the_scene() {
        let world = generate(&Pack::england(), 7);
        let club = &world.clubs[0];
        let player = Target::Player(world.squad(club.id).next().unwrap().id);
        let scene = "leaning forward on a sofa holding a game controller, a warm living room";
        let pr = candid_prompt(&world, None, player, "candid", scene, 0).unwrap();
        assert!(pr.prompt.starts_with("Leaning forward on a sofa"), "{}", pr.prompt);
        assert!(pr.prompt.contains("casual clothes"), "{}", pr.prompt);
        assert!(!pr.prompt.contains("football shirt") && !pr.prompt.contains("facing the camera"), "{}", pr.prompt);
        assert!(pr.negative.contains("studio backdrop"));
        assert!(pr.width > pr.height, "a medium shot, not a tall headshot");
        let kit = candid_prompt(&world, None, player, "candid_kit", "walking off the pitch", 0).unwrap();
        assert!(kit.prompt.contains(" kit,"), "{}", kit.prompt);
        let staff = Target::Staff(world.club_staff(club.id).next().unwrap().id);
        assert!(candid_prompt(&world, None, staff, "candid_training", "on the training pitch", 0).unwrap().prompt.contains("tracksuit"));
        assert!(is_candid("candid_kit") && !is_candid("portrait"));
    }

    #[test]
    fn every_preset_has_a_prompt() {
        let world = generate(&Pack::england(), 7);
        let club = &world.clubs[0];
        let player = world.squad(club.id).next().unwrap().id;
        let staff = world.club_staff(club.id).next().unwrap().id;
        for t in [Target::Player(player), Target::Staff(staff), Target::Owner(club.owner_id), Target::Club(club.id)] {
            for p in presets(t) {
                for s in STYLES {
                    let pr = prompt(&world, None, t, &p.key, s.key, "rain falling", 0).unwrap_or_else(|| panic!("{t:?} {}", p.key));
                    assert!(pr.prompt.contains("rain falling"), "{}", pr.prompt);
                    let flat = matches!(t, Target::Sponsor(_)) || (matches!(t, Target::Club(_)) && matches!(p.key.as_str(), "crest" | "logo"));
                    if flat && s.key == "photo" {
                        assert!(!pr.prompt.contains("natural skin texture"), "{}", pr.prompt);
                    } else {
                        assert!(pr.prompt.ends_with(&format!("{}.", s.words)), "{}", pr.prompt);
                    }
                    assert_eq!((pr.width, pr.height), (p.width, p.height));
                }
            }
        }
        // Variations change the seed, the same request does not.
        let a = prompt(&world, None, Target::Player(player), "portrait", "photo", "", 0).unwrap();
        let b = prompt(&world, None, Target::Player(player), "portrait", "photo", "", 0).unwrap();
        let c = prompt(&world, None, Target::Player(player), "portrait", "photo", "", 1).unwrap();
        assert_eq!(a.seed, b.seed);
        assert_ne!(a.seed, c.seed);
        assert!(prompt(&world, None, Target::Player(player), "crest", "photo", "", 0).is_none(), "people have no crest");
        assert!(!recipes(Target::Sponsor(1)).iter().any(|r| r.key == "night"), "sponsors should not get night match recipe");
    }

    #[test]
    fn kit_edit_names_the_club_and_keeps_the_face() {
        let world = generate(&Pack::england(), 7);
        let club = &world.clubs[0];
        let player = world.squad(club.id).next().unwrap().id;
        let t = edit_prompt(&world, None, Target::Player(player), "kit_home", "").unwrap();
        assert!(t.contains(&club.name) && t.contains("picture 2") && t.contains("picture 3") && t.contains("face"), "{t}");
        assert!(edit_prompt(&world, None, Target::Player(player), "free", "  ").is_none());
        assert!(edit_prompt(&world, None, Target::Player(player), "free", "add sunglasses").unwrap().starts_with("add sunglasses"));
        let refs = recipes(Target::Player(player)).into_iter().find(|r| r.key == "kit_home").unwrap().refs;
        assert_eq!(refs, vec!["kit_home", "crest"]);
    }

    fn pic(id: &str, kind: &str) -> Picture {
        Picture {
            id: id.into(),
            kind: kind.into(),
            source: Source::Generated,
            prompt: String::new(),
            model: String::new(),
            seed: 0,
            width: 1,
            height: 1,
            created: 0,
            parent: None,
            focus: centre(),
            favourite: false,
        }
    }

    #[test]
    fn library_fills_slots_and_keeps_chosen_pictures() {
        let t = Target::Player(1);
        let mut lib = Library::default();
        lib.add(t, pic("a", "portrait"));
        lib.add(t, pic("b", "portrait"));
        lib.add(t, pic("c", "action"));
        assert_eq!(lib.chosen("face").unwrap().id, "a", "first portrait fills the slot, later ones do not steal it");
        assert_eq!(lib.chosen("banner").unwrap().id, "c");
        lib.choose("face", Some("b")).unwrap();
        assert_eq!(lib.chosen("face").unwrap().id, "b");
        assert!(lib.choose("face", Some("zzz")).is_err());
        assert!(lib.remove("b"));
        assert!(lib.chosen("face").is_none());
        // Overflow drops the oldest picture that is not chosen or starred.
        lib.get_mut("a").unwrap().favourite = true;
        let mut dropped = Vec::new();
        for i in 0..MAX_PICTURES {
            dropped.extend(lib.add(t, pic(&format!("n{i}"), "pose")));
        }
        assert_eq!(lib.pictures.len(), MAX_PICTURES);
        assert!(lib.get("a").is_some() && lib.get("c").is_some());
        assert!(!dropped.contains(&"a".to_string()) && !dropped.contains(&"c".to_string()));
        let club = Target::Club(3);
        let mut cl = Library::default();
        cl.add(club, pic("k", "kit_home"));
        cl.add(club, pic("u", "upload"));
        assert_eq!(cl.chosen("kit_home").unwrap().id, "k");
        assert_eq!(cl.chosen.len(), 1, "an upload to a club fills no slot by itself");
    }

    #[test]
    fn target_json_matches_who() {
        assert_eq!(serde_json::to_string(&Target::Player(4)).unwrap(), r#"{"kind":"player","id":4}"#);
        assert_eq!(serde_json::to_string(&Target::User).unwrap(), r#"{"kind":"user"}"#);
        assert_eq!(serde_json::from_str::<Target>(r#"{"kind":"club","id":2}"#).unwrap(), Target::Club(2));
        assert_eq!(Target::Club(2).key(), "club-2");
    }
}
