//! How people sound when the game reads their words aloud (U3, local voice).
//!
//! Every person gets a fixed, fictional voice: a base voice picked from the
//! voice engine's own stock voices by where they are from (the accent), how
//! old they are and who they are, never a copy of a real person. The same
//! person always sounds the same.
//!
//! The model words a reply and marks how it is said (tone and pace); the game
//! then clamps that delivery to the person (a calm, even-tempered man never
//! shouts) and splits the checked words into sentences for the voice engine to
//! read one by one. The voice only reads: it never changes what happened.

use serde::{Deserialize, Serialize};

use super::chat::{Conversation, Kind, Turn};
use super::comms::{Method, Place};
use super::{name, Who};
use crate::career::Career;
use crate::model::{Personality, World};

crate::knobs! {
    KNOBS in "voice", group "ai", section "Voice";
    /// 1 = people speak with the accent of where they are from (where the voice engine has one); 0 = everyone uses a British or American English voice.
    pub ACCENTS: u8 = 1 => [0, 1];
    /// Slowest a person speaks, as a share of normal speed (old, calm or careful people lean this way).
    pub SPEED_MIN: f32 = 0.88 => [0.5, 1.0];
    /// Fastest a person speaks, as a share of normal speed (young, outgoing or impulsive people lean this way).
    pub SPEED_MAX: f32 = 1.12 => [1.0, 1.6];
    /// How much the tone and pace of a line can change the speed, as a share (0.08 = up to 8% faster when excited).
    pub TONE_SPEED: f32 = 0.08 => [0.0, 0.3];
    /// Least emotion any line carries (the emotion engine's "exaggeration"; 0.5 is neutral).
    pub EMOTION_MIN: f32 = 0.3 => [0.0, 1.0];
    /// Most emotion any line may carry, for the most fiery person in the angriest mood.
    pub EMOTION_MAX: f32 = 0.9 => [0.3, 2.0];
    /// How much a steady temperament holds back an angry or excited line (0 = not at all, 1 = calm people always sound calm).
    pub CALM_HOLDS: f32 = 0.6 => [0.0, 1.0];
    /// Below this temperament (1-100) a person may really shout; above it, an "angry" line is read as "annoyed".
    pub SHOUT_BELOW: i32 = 40 => [0, 100];
    /// Pause after each sentence, in milliseconds (a "slow" line pauses half as long again).
    pub PAUSE_MS: i32 = 160 => [0, 1500];
    /// Longest stretch read in one go, in characters; longer sentences are split at commas.
    pub SENTENCE_MAX: i32 = 200 => [60, 600];
    /// Widest pitch shift between people, in cents (100 = a semitone), so two people with the same stock voice still differ.
    pub PITCH_SPREAD: i32 = 70 => [0, 300];
}

/// A stock voice of the built-in engine (Kokoro v1.0 speaker ids).
#[derive(Debug, Clone, Copy)]
struct Stock {
    id: u16,
    name: &'static str,
}

const fn s(id: u16, name: &'static str) -> Stock {
    Stock { id, name }
}

const BRITISH: &[Stock] = &[s(24, "bm_daniel"), s(25, "bm_fable"), s(26, "bm_george"), s(27, "bm_lewis")];
const AMERICAN: &[Stock] =
    &[s(11, "am_adam"), s(12, "am_echo"), s(13, "am_eric"), s(14, "am_fenrir"), s(15, "am_liam"), s(16, "am_michael"), s(17, "am_onyx"), s(18, "am_puck")];
const SPANISH: &[Stock] = &[s(29, "em_alex")];
const PORTUGUESE: &[Stock] = &[s(43, "pm_alex")];
const ITALIAN: &[Stock] = &[s(36, "im_nicola")];
const HINDI: &[Stock] = &[s(33, "hm_omega"), s(34, "hm_psi")];
const JAPANESE: &[Stock] = &[s(41, "jm_kumo")];
const CHINESE: &[Stock] = &[s(49, "zm_yunjian"), s(50, "zm_yunxi"), s(51, "zm_yunxia"), s(52, "zm_yunyang")];

// Women's voices (Kokoro v1.0 ids), for a female manager and the secretary.
const BRITISH_F: &[Stock] = &[s(20, "bf_alice"), s(21, "bf_emma"), s(22, "bf_isabella"), s(23, "bf_lily")];
const AMERICAN_F: &[Stock] = &[s(2, "af_bella"), s(3, "af_heart"), s(6, "af_nicole"), s(9, "af_sarah")];
const SPANISH_F: &[Stock] = &[s(28, "ef_dora")];
const PORTUGUESE_F: &[Stock] = &[s(42, "pf_dora")];
const ITALIAN_F: &[Stock] = &[s(35, "if_sara")];
const HINDI_F: &[Stock] = &[s(31, "hf_alpha"), s(32, "hf_beta")];
const JAPANESE_F: &[Stock] = &[s(37, "jf_alpha")];
const CHINESE_F: &[Stock] = &[s(47, "zf_xiaoxiao"), s(48, "zf_xiaoyi")];

/// The women's voices for an accent.
fn female(stock: &'static [Stock]) -> &'static [Stock] {
    match stock.first().map(|x| x.id) {
        Some(29) => SPANISH_F,
        Some(43) => PORTUGUESE_F,
        Some(36) => ITALIAN_F,
        Some(33) => HINDI_F,
        Some(41) => JAPANESE_F,
        Some(49) => CHINESE_F,
        Some(11) => AMERICAN_F,
        _ => BRITISH_F,
    }
}

/// Where an accent comes from, by nationality code.
fn accent_of(nation: &str) -> (&'static str, &'static [Stock], &'static str) {
    match nation {
        "ESP" | "ARG" | "MEX" | "COL" | "URU" | "CHI" | "PER" | "ECU" | "PAR" | "VEN" | "BOL" | "CRC" | "HON" | "PAN" | "CUB" | "DOM" | "SLV" | "GUA"
        | "NCA" | "PUR" => ("Spanish", SPANISH, "us"),
        "POR" | "BRA" | "ANG" | "MOZ" | "CPV" | "GNB" | "STP" | "TLS" => ("Portuguese", PORTUGUESE, "us"),
        "ITA" | "SMR" => ("Italian", ITALIAN, "us"),
        "IND" | "PAK" | "BAN" | "SRI" | "NEP" => ("South Asian", HINDI, "us"),
        "JPN" => ("Japanese", JAPANESE, "us"),
        "CHN" | "HKG" | "TPE" | "MAC" => ("Chinese", CHINESE, "us"),
        "USA" | "CAN" => ("American", AMERICAN, "us"),
        _ => ("British", BRITISH, "gb"),
    }
}

/// Nations whose English sounds British rather than American.
fn british_english(nation: &str) -> bool {
    matches!(
        nation,
        "ENG" | "SCO" | "WAL" | "NIR" | "IRL" | "AUS" | "NZL" | "RSA" | "JAM" | "NGA" | "GHA" | "KEN" | "ZIM" | "ZAM" | "UGA" | "TRI" | "BAR" | "MLT" | "GIB"
    )
}

/// One person's fixed voice.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct VoiceProfile {
    /// The person (`who.key()`), also the cache key.
    pub key: String,
    pub name: String,
    /// "Spanish", "British"…, for the voice test page.
    pub accent: String,
    /// The built-in engine's speaker id and its stock name.
    pub speaker: u16,
    pub stock: String,
    /// "gb" or "us": which English word list the built-in engine reads with.
    pub english: String,
    /// Normal speaking speed, as a share of the engine's (0.88 to 1.12 by default).
    pub speed: f32,
    /// Pitch shift in cents, applied while playing, so people sharing a stock voice differ.
    pub pitch: i32,
    /// How far this person lets emotion show, 0 (steady) to 1 (fiery).
    pub fire: f32,
    /// Temperament, 1-100 (50 when unknown): low shouts, high stays calm.
    pub temperament: i32,
    /// A stable number for this person, for engines that pick from a list of voices.
    pub seed: u64,
    /// In words: "British, quick, steady".
    pub summary: String,
}

/// FNV-1a, so the voice never changes between runs.
fn hash(text: &str) -> u64 {
    text.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3))
}

fn trait_or(p: Option<&Personality>, name: &str) -> i32 {
    match p.and_then(|p| p.get(name)).map(i32::from) {
        Some(v) if v > 0 => v,
        _ => 50,
    }
}

/// This person's voice. The same person always gets the same voice.
pub fn profile(world: &World, career: &Career, who: Who) -> VoiceProfile {
    if who == Who::User {
        return user_profile(career);
    }
    let full = name(world, career, who);
    let person = super::room::person(world, who);
    let nation = person.map(|p| p.nationality.as_str()).unwrap_or("ENG");
    let age = person.map(|p| p.birth_date.age_on(career.date) as i32).unwrap_or(35);
    let p = super::prompt::personality(world, who);
    let traits = Traits {
        temperament: trait_or(p, "temperament"),
        extroversion: trait_or(p, "extroversion"),
        impulsive: trait_or(p, "impulsiveness"),
        patience: trait_or(p, "patience"),
    };
    build(&who.key(), &full, nation, age, traits, false)
}

/// The player's own voice (the manager on the touchline and in team talks):
/// from the new-game profile (nationality, age, and a woman's voice for a
/// female manager). Even-tempered, so it never really shouts.
pub fn user_profile(career: &Career) -> VoiceProfile {
    let me = &career.profile;
    let full = me.name().unwrap_or_else(|| "You".into());
    let nation = if me.nationality.trim().is_empty() { "ENG" } else { me.nationality.as_str() };
    let age = me.birth_date.map(|b| crate::career::profile::age_on(b, career.date)).unwrap_or(45);
    let female = me.gender == crate::career::profile::Gender::Female;
    let traits = Traits { temperament: 55, extroversion: 60, impulsive: 50, patience: 50 };
    build("user", &full, nation, age, traits, female)
}

/// The assistant's fixed voice for each personality: the secretary, the
/// assistant manager and the analyst always sound the same, in every save.
pub fn persona_profile(persona: &str) -> VoiceProfile {
    let (name, stock, accent, english, speed, pitch, summary) = match persona {
        "assistant_manager" => ("Assistant manager", s(26, "bm_george"), "British", "gb", 0.98, -20, "British, even-paced, steady"),
        "analyst" => ("Analyst", s(13, "am_eric"), "American", "us", 1.04, 0, "American, quick, steady"),
        _ => ("Secretary", s(21, "bf_emma"), "British", "gb", 1.0, 0, "British, even-paced, warm"),
    };
    VoiceProfile {
        key: format!("assistant:{persona}"),
        name: name.into(),
        accent: accent.into(),
        speaker: stock.id,
        stock: stock.name.into(),
        english: english.into(),
        speed,
        pitch,
        fire: 0.2,
        temperament: 80,
        seed: hash(persona),
        summary: summary.into(),
    }
}

/// A voice for someone the game knows only by a name or a label ("Fourth
/// official", "Their bench", a fan on Kickfeed): fixed by the words.
pub fn anon_profile(label: &str) -> VoiceProfile {
    let t = Traits { temperament: 50, extroversion: 55, impulsive: 50, patience: 50 };
    build(&format!("anon:{}", label.to_lowercase()), label, "ENG", 38, t, false)
}

#[derive(Debug, Clone, Copy)]
struct Traits {
    temperament: i32,
    extroversion: i32,
    impulsive: i32,
    patience: i32,
}

fn build(key: &str, full: &str, nation: &str, age: i32, t: Traits, woman: bool) -> VoiceProfile {
    let h = hash(&format!("{key}|{full}"));
    let Traits { temperament, extroversion, impulsive, patience } = t;

    let (mut accent, mut stock, mut english) = accent_of(nation);
    if ACCENTS() == 0 && !matches!(accent, "British" | "American") {
        (accent, stock, english) = if british_english(nation) || h & 4 == 0 { ("British", BRITISH, "gb") } else { ("American", AMERICAN, "us") };
    }
    // Nations without a voice of their own speak British or American
    // English (half and half, by the hash), so a big squad is not all one voice.
    if accent == "British" && !british_english(nation) && h & 8 == 0 {
        (accent, stock, english) = ("American", AMERICAN, "us");
    }
    if woman {
        stock = female(stock);
    }
    let pick = stock[((h >> 8) % stock.len() as u64) as usize];

    // Pace: young, outgoing and impulsive people talk faster; older,
    // patient people slower. Plus a little of the person's own.
    let lean =
        (extroversion - 50) as f32 / 50.0 * 0.4 + (impulsive - 50) as f32 / 50.0 * 0.3 - (patience - 50) as f32 / 50.0 * 0.2 - (age - 30) as f32 / 30.0 * 0.3
            + ((h >> 20) % 100) as f32 / 100.0 * 0.4
            - 0.2;
    let (lo, hi) = (SPEED_MIN(), SPEED_MAX());
    let speed = (1.0 + lean.clamp(-1.0, 1.0) * if lean < 0.0 { 1.0 - lo } else { hi - 1.0 }).clamp(lo.min(hi), hi.max(lo));
    // Pitch: older a touch lower, the rest spread by the hash.
    let spread = PITCH_SPREAD().max(0);
    let pitch = if spread == 0 { 0 } else { ((h >> 32) % (2 * spread as u64 + 1)) as i32 - spread - ((age - 30).clamp(0, 30) * spread / 90) };
    let fire = ((100 - temperament) as f32 / 100.0 * 0.6 + (impulsive as f32 / 100.0) * 0.25 + (extroversion as f32 / 100.0) * 0.15).clamp(0.0, 1.0);
    let pace_word = if speed >= 1.04 {
        "quick"
    } else if speed <= 0.96 {
        "unhurried"
    } else {
        "even-paced"
    };
    let temper_word = if temperament < SHOUT_BELOW() {
        "fiery"
    } else if temperament >= 70 {
        "steady"
    } else {
        "lively"
    };
    VoiceProfile {
        key: key.to_string(),
        name: full.to_string(),
        accent: accent.to_string(),
        speaker: pick.id,
        stock: pick.name.to_string(),
        english: english.to_string(),
        speed,
        pitch: pitch.clamp(-300, 300),
        fire,
        temperament,
        seed: h,
        summary: format!("{accent}, {pace_word}, {temper_word}"),
    }
}

/// How one line is read aloud, after the game has clamped the model's tone
/// to the person.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Delivery {
    /// The tone actually used (after clamping).
    pub tone: String,
    /// Speed for the engine, as a share of normal.
    pub speed: f32,
    /// Emotion for engines that have it (Chatterbox "exaggeration"; 0.5 neutral).
    pub emotion: f32,
    /// Chatterbox "cfg weight": lower is more expressive and faster.
    pub guidance: f32,
    /// Pause after each sentence, in milliseconds.
    pub pause_ms: u32,
    /// A non-speech sound for engines that read tags (Orpheus): "sigh", "chuckle"…
    pub sound: Option<String>,
}

/// The tones the model may ask for, with how strong each is (0 to 1) and
/// which way it moves the pace.
const TONES: &[(&str, f32, f32)] = &[
    ("calm", 0.15, -0.5),
    ("warm", 0.45, 0.0),
    ("evasive", 0.3, -0.3),
    ("sad", 0.35, -1.0),
    ("nervous", 0.55, 0.6),
    ("firm", 0.5, -0.2),
    ("annoyed", 0.65, 0.3),
    ("excited", 0.85, 1.0),
    ("angry", 1.0, 0.6),
];

/// Reads the model's tone and pace for this person. Unknown words count as calm.
pub fn deliver(p: &VoiceProfile, tone: Option<&str>, pace: Option<&str>) -> Delivery {
    let asked = tone.map(|t| t.trim().to_lowercase()).unwrap_or_default();
    let mut tone = TONES.iter().find(|(n, _, _)| asked == *n || asked.starts_with(n)).map(|t| t.0).unwrap_or("calm");
    // A steady person never shouts: "angry" is read as "annoyed".
    if tone == "angry" && p.temperament >= SHOUT_BELOW() {
        tone = "annoyed";
    }
    let &(_, strength, lean) = TONES.iter().find(|(n, _, _)| *n == tone).unwrap_or(&TONES[0]);
    // How much shows: the tone's strength, held back by a steady temperament.
    let holds = CALM_HOLDS().clamp(0.0, 1.0);
    let shown = strength * (1.0 - holds * (1.0 - p.fire));
    let (lo, hi) = (EMOTION_MIN(), EMOTION_MAX().max(EMOTION_MIN()));
    let emotion = lo + (hi - lo) * shown.clamp(0.0, 1.0);
    let pace_lean = match pace.map(|x| x.trim().to_lowercase()).as_deref() {
        Some("slow") => -1.0,
        Some("fast") | Some("quick") => 1.0,
        _ => 0.0,
    };
    let swing = TONE_SPEED().max(0.0);
    let speed = (p.speed * (1.0 + swing * (lean * 0.6 + pace_lean * 0.6).clamp(-1.0, 1.0))).clamp(0.5, 2.0);
    let pause = PAUSE_MS().max(0) as f32
        * if pace_lean < 0.0 {
            1.5
        } else if pace_lean > 0.0 {
            0.7
        } else {
            1.0
        };
    let sound = match tone {
        "annoyed" | "sad" => Some("sigh"),
        "warm" => Some("chuckle"),
        "nervous" => Some("gasp"),
        _ => None,
    };
    Delivery {
        tone: tone.to_string(),
        speed,
        emotion,
        // More emotion reads better with less guidance (the engine's own advice).
        guidance: (0.5 - (emotion - 0.5).max(0.0) * 0.4).clamp(0.2, 0.6),
        pause_ms: pause as u32,
        sound: sound.map(String::from),
    }
}

/// The words as spoken: stage directions ("*laughs*", "(smiles)"), markup
/// and @ signs go; the rest is left exactly as checked.
pub fn speakable(text: &str) -> String {
    // "@[Adam Smith](player:7)" reads as "Adam Smith".
    let plain = super::mentions::plain(text);
    let text = plain.as_str();
    let mut out = String::with_capacity(text.len());
    let mut skip: Option<char> = None;
    for ch in text.chars() {
        match (skip, ch) {
            (Some(end), c) if c == end => skip = None,
            (Some(_), _) => {}
            (None, '*') => skip = Some('*'),
            (None, '[') => skip = Some(']'),
            (None, '(') if looks_like_direction(text) => skip = Some(')'),
            (None, '@' | '_' | '#' | '~' | '`') => {}
            (None, c) => out.push(c),
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Brackets that hold a stage direction ("(smiles)") rather than words.
fn looks_like_direction(text: &str) -> bool {
    const ACTS: [&str; 10] = ["(smile", "(laugh", "(sigh", "(shrug", "(pause", "(grin", "(nod", "(chuckl", "(shakes", "(leans"];
    let low = text.to_lowercase();
    ACTS.iter().any(|a| low.contains(a))
}

const SHORT_FORMS: [&str; 9] = ["mr", "mrs", "ms", "dr", "st", "vs", "no", "jr", "sr"];

/// Splits a line into sentences to read one by one, so the first is heard
/// while the next is still being made. Long sentences are split at commas.
pub fn sentences(text: &str) -> Vec<String> {
    let text = speakable(text);
    let mut out = Vec::new();
    let mut cur = String::new();
    let chars: Vec<char> = text.chars().collect();
    for (i, &c) in chars.iter().enumerate() {
        cur.push(c);
        if matches!(c, '.' | '!' | '?' | '…') {
            let next = chars.get(i + 1).copied();
            let after = chars.get(i + 2).copied();
            let ends = match next {
                None => true,
                Some(n) if n.is_whitespace() => after.is_none_or(|a| a.is_uppercase() || a.is_numeric() || a == '"' || a == '\'' || a == '“'),
                Some('"' | '”' | '\'') => true,
                _ => false,
            };
            let word = cur.trim_end_matches(['.', '!', '?']).rsplit(|x: char| !x.is_alphabetic()).next().unwrap_or("").to_lowercase();
            if ends && !(c == '.' && SHORT_FORMS.contains(&word.as_str())) {
                push_sentence(&mut out, &cur);
                cur.clear();
            }
        }
    }
    push_sentence(&mut out, &cur);
    out
}

fn push_sentence(out: &mut Vec<String>, s: &str) {
    let s = s.trim().trim_start_matches(['"', '”']).trim();
    if s.chars().all(|c| !c.is_alphanumeric()) {
        return;
    }
    let max = SENTENCE_MAX().max(60) as usize;
    if s.chars().count() <= max {
        out.push(s.to_string());
        return;
    }
    // Too long to read in one go: split at commas, semicolons or dashes.
    let mut part = String::new();
    for piece in s.split_inclusive([',', ';', '—', '–']) {
        if !part.is_empty() && part.chars().count() + piece.chars().count() > max {
            out.push(part.trim().to_string());
            part.clear();
        }
        part.push_str(piece);
    }
    if !part.trim().is_empty() {
        out.push(part.trim().to_string());
    }
}

/// The room a talk happens in, for how the voice sounds: "phone",
/// "office", "dressing_room", "press_room", "training_ground", "stadium", "home".
pub fn room(conv: &Conversation) -> &'static str {
    if matches!(conv.kind, Kind::Press { .. }) {
        return "press_room";
    }
    match conv.method {
        Method::Phone | Method::KickChat => return "phone",
        Method::TeamMeeting => return "dressing_room",
        _ => {}
    }
    if matches!(conv.kind, Kind::Team) {
        return "dressing_room";
    }
    match conv.place {
        Place::Office => "office",
        Place::TrainingGround => "training_ground",
        Place::Stadium => "stadium",
        Place::Town => "office",
        Place::Away => "home",
    }
}

/// Who said a line of a conversation (None for the player's own lines).
pub fn speaker(conv: &Conversation, turn: &Turn) -> Option<Who> {
    if turn.user {
        return None;
    }
    let Some(said_by) = turn.speaker.as_deref().filter(|s| !s.trim().is_empty()) else { return Some(conv.with) };
    let same = |n: &str| n.eq_ignore_ascii_case(said_by) || said_by.to_lowercase().starts_with(&n.to_lowercase());
    if let Some(m) = conv.room.as_ref().and_then(|r| r.members.iter().find(|m| same(&m.name))) {
        return Some(m.who);
    }
    if let Some(r) = conv.presser.as_ref().and_then(|p| p.reporters.iter().find(|r| same(&r.name))) {
        return Some(Who::Journalist(r.id));
    }
    if let Some(g) = conv.presser.as_ref().and_then(|p| p.guest.as_ref()).filter(|g| same(&g.name)) {
        return Some(g.who);
    }
    Some(conv.with)
}

/// One line ready to be read: who, the words in sentences, how and where.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Line {
    pub voice: VoiceProfile,
    pub delivery: Delivery,
    pub sentences: Vec<String>,
    pub room: String,
    /// The whole line, as shown on screen (subtitles are always on).
    pub text: String,
    /// Someone else chipping in: played a little over the end of the line before.
    pub cuts_in: bool,
}

/// The line at `index` of a conversation, ready to read (None for the
/// player's own lines, stage notes and empty ones).
pub fn turn_line(world: &World, career: &Career, conv: &Conversation, index: usize) -> Option<Line> {
    let turn = conv.turns.get(index)?;
    if turn.user || (turn.tone.as_deref() == Some("room") && turn.speaker.is_none()) {
        return None;
    }
    let who = speaker(conv, turn)?;
    if who == Who::User {
        return None;
    }
    let voice = profile(world, career, who);
    let tone = match turn.tone.as_deref() {
        Some("aside" | "room") | None => None,
        t => t,
    };
    let delivery = deliver(&voice, tone, turn.pace.as_deref());
    let sentences = sentences(&turn.text);
    if sentences.is_empty() {
        return None;
    }
    let cuts_in = turn.tone.as_deref() == Some("aside") || turn.text.trim_start().starts_with(['—', '-']);
    Some(Line { voice, delivery, sentences, room: room(conv).to_string(), text: turn.text.clone(), cuts_in })
}

/// Who a speaker's name in a scene belongs to (team talks, the bench, the
/// touchline): the player first, then the club's own people, the officials
/// and reporters, then anyone in the world with that exact name. None for a
/// label such as "Fourth official" (it gets a voice of its own, see
/// [`anon_profile`]).
pub fn who_named(world: &World, career: &Career, name: &str) -> Option<Who> {
    let n = name.trim();
    if n.is_empty() {
        return None;
    }
    let low = n.to_lowercase();
    if low == "you" || career.profile.name().is_some_and(|m| m.eq_ignore_ascii_case(n)) {
        return Some(Who::User);
    }
    let club = career.club_id;
    let same = |full: String| full.eq_ignore_ascii_case(n);
    if let Some(p) = world.squad(club).find(|p| same(p.person.full_name())) {
        return Some(Who::Player(p.id));
    }
    if let Some(st) = world.staff.iter().find(|st| st.club_id == Some(club) && same(st.person.full_name())) {
        return Some(Who::Staff(st.id));
    }
    // "Smith" for a player of ours, when only one has that surname.
    let mut by_last = world.squad(club).filter(|p| p.person.last_name.eq_ignore_ascii_case(n));
    if let (Some(p), None) = (by_last.next(), by_last.next()) {
        return Some(Who::Player(p.id));
    }
    if let Some(r) = world.referees.iter().find(|r| same(r.person.full_name())) {
        return Some(Who::Referee(r.id));
    }
    if let Some(j) = world.journalists.iter().find(|j| same(j.person.full_name())) {
        return Some(Who::Journalist(j.id));
    }
    if let Some(st) = world.staff.iter().find(|st| same(st.person.full_name())) {
        return Some(Who::Staff(st.id));
    }
    if let Some(p) = world.players.iter().find(|p| same(p.person.full_name())) {
        return Some(Who::Player(p.id));
    }
    world.agents.iter().find(|a| same(a.person.full_name())).map(|a| Who::Agent(a.id))
}

/// One line of a scene to read (team talks, shouts, the bench, officials,
/// the assistant, Kickfeed). The speaker is a known person (`who`), a name
/// to look up, or the assistant's personality (`persona`).
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct SayLine {
    pub who: Option<Who>,
    pub name: Option<String>,
    pub persona: Option<String>,
    pub text: String,
    pub tone: Option<String>,
    pub pace: Option<String>,
    /// Read only the first sentence (one of many voices answering at once).
    pub short: bool,
}

/// A scene line, ready to read. Narration (no speaker at all) is not read.
pub fn say_line(world: &World, career: &Career, line: &SayLine, room: &str) -> Option<Line> {
    let voice = if let Some(p) = line.persona.as_deref() {
        persona_profile(p)
    } else if let Some(who) = line.who {
        profile(world, career, who)
    } else {
        let n = line.name.as_deref().map(str::trim).filter(|n| !n.is_empty())?;
        match who_named(world, career, n) {
            Some(who) => profile(world, career, who),
            None => anon_profile(n),
        }
    };
    let delivery = deliver(&voice, line.tone.as_deref(), line.pace.as_deref());
    let mut sentences = sentences(&line.text);
    if line.short {
        sentences.truncate(1);
    }
    if sentences.is_empty() {
        return None;
    }
    let cuts_in = line.text.trim_start().starts_with(['—', '-']);
    Some(Line { voice, delivery, sentences, room: room.to_string(), text: line.text.clone(), cuts_in })
}

/// The assistant's line, which needs no career (only `persona` lines).
pub fn say_line_alone(line: &SayLine, room: &str) -> Option<Line> {
    let voice = persona_profile(line.persona.as_deref()?);
    let delivery = deliver(&voice, line.tone.as_deref(), line.pace.as_deref());
    let mut sentences = sentences(&line.text);
    if line.short {
        sentences.truncate(1);
    }
    if sentences.is_empty() {
        return None;
    }
    Some(Line { voice, delivery, sentences, room: room.to_string(), text: line.text.clone(), cuts_in: false })
}

/// Any person's line, outside a conversation (the voice test page, the bench).
pub fn line_for(world: &World, career: &Career, who: Who, text: &str, tone: Option<&str>, pace: Option<&str>, room: &str) -> Option<Line> {
    if who == Who::User {
        return None;
    }
    let voice = profile(world, career, who);
    let delivery = deliver(&voice, tone, pace);
    let sentences = sentences(text);
    if sentences.is_empty() {
        return None;
    }
    Some(Line { voice, delivery, sentences, room: room.to_string(), text: text.to_string(), cuts_in: false })
}
