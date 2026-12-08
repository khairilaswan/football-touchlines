//! Touchline confrontations: during play the manager can have a go at (or a
//! word with) the fourth official, the referee, an assistant referee, the
//! other manager, the other bench, his own fans, their fans or the ball
//! boys. Each has a few ready-made approaches (from a calm question to
//! storming onto the pitch), and any of them can carry the manager's own
//! words.
//!
//! With AI on, the language model writes the scene and reads how heated the
//! manager was (`heat`, 0 to 100), and decides how it lands with his
//! players, theirs, the fans, the board, the other manager and the referee,
//! inside the caps here (editable in the Developer Studio, AI words >
//! Touchline confrontations). A verdict it cannot read changes nothing; a
//! model that does not answer leaves the game's own rules in charge, as with
//! AI off.
//!
//! The model never hands out cards. The game rolls the officials' response
//! from the heat, the referee's strictness, the occasion and what has
//! already happened (warnings first, then a yellow, then the stands), so the
//! chances stay where the Developer Studio puts them. Being sent to the
//! stands takes the manager's voice away for the rest of the match (subs and
//! tactics are phoned down to the bench) and brings a fine and a touchline
//! ban; provoking the other fans or grabbing a ball boy's ball can bring a
//! charge after the match. Bans are served in competitive matches: the
//! manager watches from the stands from kick-off. The press, the papers and
//! Kickfeed pick up the big ones.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::live::LiveSession;
use super::teamtalk::Said;
use super::{Career, FixtureKind};
use crate::matchsim::engine::MatchCommand;
use crate::model::{Id, World};
use crate::rng::{hash_str, Rng};
use crate::talk::prompt::{self, Prompt};
use crate::talk::Who;

crate::knobs! {
    KNOBS in "confront", group "ai", section "Touchline confrontations";
    /// 1 = the manager can turn to them during play; 0 = hidden.
    pub ON: [u8; 8] = [1, 1, 1, 1, 1, 1, 1, 1] => labels [
        "The fourth official",
        "The referee",
        "An assistant referee",
        "The other manager",
        "The other bench",
        "Our fans",
        "Their fans",
        "The ball boys",
    ];
    /// How likely the officials are to act on a heated moment, in % of the normal chance (0 = never a card, 200 = twice as often).
    pub RISK: i32 = 100 => [0, 300];
    /// How heated (0-100) the manager can get before the officials might act at all.
    pub SAFE_HEAT: i32 = 25 => [0, 90];
    /// Of the cards shown, the share (%) that is a straight red rather than a yellow.
    pub RED_SHARE: i32 = 20 => [0, 100];
    /// Extra chance (%) of a warning when the officials do not show a card.
    pub WARN: i32 = 35 => [0, 100];
    /// Warnings before the next one becomes a yellow card.
    pub WARNINGS_TO_YELLOW: i32 = 2 => [1, 5];
    /// Match minutes between two confrontations.
    pub COOLDOWN: i32 = 3 => [0, 20];
    /// How far the AI's reading of the heat may move from the approach's own (the chosen approach still matters).
    pub HEAT_SPREAD: i32 = 30 => [0, 100];
    /// Share (%) of a heated moment's risk that becomes a charge after the match, for provoking their fans or grabbing a ball boy.
    pub CHARGE: i32 = 60 => [0, 100];
    /// Touchline ban, in competitive matches, for being sent to the stands.
    pub BAN_RED: i32 = 1 => [0, 6];
    /// Touchline ban, in competitive matches, for a serious charge (heat 80 or more).
    pub BAN_CHARGE: i32 = 1 => [0, 6];
    /// Yellow cards in a season that bring a one-match touchline ban (0 = never).
    pub YELLOWS_FOR_BAN: i32 = 5 => [0, 15];
    /// Fine for being sent to the stands, in thousands.
    pub FINE_RED: i32 = 10 => [0, 500];
    /// Fine for a charge after the match, in thousands.
    pub FINE_CHARGE: i32 = 20 => [0, 500];
    /// 1 = a manager in the stands may still give the half-time team talk; 0 = the assistant has to.
    pub STANDS_TALKS: u8 = 0 => [0, 1];
    /// Most one confrontation can move our players' mood, fire or focus, in tenths (less when the last one was recent).
    pub SQUAD: i32 = 2 => [0, 10];
    /// Most one confrontation can move their players' mood, fire or focus, in tenths.
    pub THEM: i32 = 2 => [0, 10];
    /// Most all confrontations in one half can move either side's mood, fire or focus, in tenths.
    pub HALF: i32 = 4 => [0, 20];
    /// Most one confrontation can move the fans' mood (Kickfeed fan mood, -100..100).
    pub FANS: i32 = 4 => [0, 30];
    /// Most one confrontation can move the board's confidence (0..100).
    pub BOARD: i32 = 2 => [0, 15];
    /// Most one confrontation can move how the other manager sees you (respect and rivalry, each).
    pub RIVAL: i32 = 8 => [0, 25];
    /// Most one confrontation can move how the referee sees you (respect and trust, each).
    pub REFEREE: i32 = 8 => [0, 25];
    /// Most all confrontations in one match can move the fans' mood together.
    pub FANS_TOTAL: i32 = 8 => [0, 50];
    /// Most all confrontations in one match can move the board's confidence together.
    pub BOARD_TOTAL: i32 = 3 => [0, 20];
}

/// Who the manager turns to.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "snake_case")]
pub enum Target {
    FourthOfficial,
    Referee,
    Linesman,
    TheirManager,
    TheirBench,
    OurFans,
    TheirFans,
    BallBoys,
}

impl Target {
    pub const ALL: [Target; 8] = [
        Target::FourthOfficial,
        Target::Referee,
        Target::Linesman,
        Target::TheirManager,
        Target::TheirBench,
        Target::OurFans,
        Target::TheirFans,
        Target::BallBoys,
    ];

    fn index(self) -> usize {
        Target::ALL.iter().position(|t| *t == self).unwrap_or(0)
    }

    /// Switched on in the Developer Studio.
    pub fn on(self) -> bool {
        ON()[self.index()] != 0
    }

    pub fn label(self) -> &'static str {
        match self {
            Target::FourthOfficial => "Fourth official",
            Target::Referee => "Referee",
            Target::Linesman => "Assistant referee",
            Target::TheirManager => "Their manager",
            Target::TheirBench => "Their bench",
            Target::OurFans => "Our fans",
            Target::TheirFans => "Their fans",
            Target::BallBoys => "Ball boys",
        }
    }

    /// Whether the officials see it and may act on it.
    fn officials_see(self) -> f32 {
        match self {
            Target::Referee => 1.2,
            Target::FourthOfficial | Target::Linesman | Target::BallBoys => 1.0,
            Target::TheirManager | Target::TheirBench => 0.8,
            Target::TheirFans => 0.5,
            Target::OurFans => 0.2,
        }
    }

    fn official(self) -> bool {
        matches!(self, Target::FourthOfficial | Target::Referee | Target::Linesman)
    }

    /// What the verdict may change.
    fn allows(self, k: Key) -> bool {
        use Target::*;
        match k {
            Key::Squad | Key::Fans | Key::Board => true,
            Key::Them => matches!(self, TheirManager | TheirBench | TheirFans | BallBoys | Referee),
            Key::Rival => matches!(self, TheirManager | TheirBench),
            Key::Referee => matches!(self, FourthOfficial | Referee | Linesman | BallBoys),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Key {
    Squad,
    Them,
    Fans,
    Board,
    Rival,
    Referee,
}

/// A ready-made approach: what the manager does.
#[derive(Debug, Clone, Copy)]
pub struct Approach {
    pub id: &'static str,
    pub target: Target,
    pub label: &'static str,
    pub blurb: &'static str,
    /// How heated it is, 0 to 100; `None` for the manager's own words only.
    pub heat: Option<u8>,
    deed: &'static str,
}

const fn a(id: &'static str, target: Target, label: &'static str, blurb: &'static str, heat: Option<u8>, deed: &'static str) -> Approach {
    Approach { id, target, label, blurb, heat, deed }
}

use Target as T;

/// Every approach, by target.
pub const APPROACHES: &[Approach] = &[
    a(
        "question",
        T::FourthOfficial,
        "Ask about a decision",
        "Calmly ask the fourth official what that was for.",
        Some(10),
        "calmly asks the fourth official about a decision",
    ),
    a(
        "time",
        T::FourthOfficial,
        "Demand more added time",
        "Point at your watch and demand more added time.",
        Some(30),
        "points at his watch and demands more added time from the fourth official",
    ),
    a(
        "protest",
        T::FourthOfficial,
        "Protest a decision",
        "Protest loudly to the fourth official.",
        Some(45),
        "protests loudly to the fourth official about a decision",
    ),
    a(
        "rant",
        T::FourthOfficial,
        "Lose your temper",
        "Let him have it. Officials do not like this.",
        Some(80),
        "loses his temper and rants at the fourth official",
    ),
    a(
        "word",
        T::Referee,
        "A word as he passes",
        "Catch the referee's ear when he comes near the dugout.",
        Some(20),
        "has a word with the referee as he runs past the dugout",
    ),
    a(
        "protest",
        T::Referee,
        "Protest a decision",
        "Wave your arms and protest the decision to the referee.",
        Some(50),
        "protests a decision to the referee, arms waving",
    ),
    a(
        "sarcastic",
        T::Referee,
        "Sarcastic applause",
        "Slow-clap the referee. He will see it.",
        Some(70),
        "gives the referee a slow, sarcastic round of applause",
    ),
    a(
        "storm",
        T::Referee,
        "Storm onto the pitch",
        "March out of your area at him. Very likely the stands.",
        Some(92),
        "storms out of his technical area onto the pitch to confront the referee",
    ),
    a(
        "flag",
        T::Linesman,
        "Question the flag",
        "Ask the assistant referee near you about his flag.",
        Some(30),
        "questions the assistant referee about his flag",
    ),
    a("rant", T::Linesman, "Give him an earful", "Let the assistant referee know exactly what you think.", Some(75), "gives the assistant referee an earful"),
    a("word", T::TheirManager, "A friendly word", "A smile and a word with the other manager.", Some(5), "has a friendly word with the other manager"),
    a(
        "mind",
        T::TheirManager,
        "Mind games",
        "Needle him: about the score, his job, his tactics.",
        Some(35),
        "plays mind games with the other manager on the touchline",
    ),
    a(
        "square",
        T::TheirManager,
        "Square up to him",
        "Go nose to nose with him. The officials will step in.",
        Some(85),
        "squares up to the other manager, nose to nose",
    ),
    a(
        "sit",
        T::TheirBench,
        "Tell them to sit down",
        "Their bench keeps jumping up at every decision. Tell them.",
        Some(40),
        "tells the other bench to sit down and stop hounding the officials",
    ),
    a(
        "time",
        T::TheirBench,
        "Accuse them of time-wasting",
        "Complain loudly that they are killing the game.",
        Some(35),
        "loudly accuses the other bench of time-wasting",
    ),
    a("mock", T::TheirBench, "Mock their bench", "Wind them up. They may bite, and so may the referee.", Some(60), "mocks the other bench"),
    a(
        "rally",
        T::OurFans,
        "Get the crowd going",
        "Turn to the stands and wind them up for the team.",
        Some(0),
        "turns to his own supporters and whips them up, arms raised",
    ),
    a("calm", T::OurFans, "Calm them down", "Ask them to keep their heads and back the team.", Some(0), "turns to his own supporters and gestures for calm"),
    a("applaud", T::OurFans, "Applaud them", "Thank them for their noise.", Some(0), "applauds his own supporters"),
    a(
        "laugh",
        T::TheirFans,
        "Laugh off their abuse",
        "Smile and wave at the abuse coming your way.",
        Some(10),
        "smiles and waves at the abuse coming from the other fans",
    ),
    a(
        "applaud",
        T::TheirFans,
        "Applaud them",
        "Applaud their fans. Classy, or cheeky, depending on the score.",
        Some(15),
        "applauds the other team's supporters",
    ),
    a("ear", T::TheirFans, "Cup your ear", "Cup your ear at their end. Provocation risks a charge.", Some(65), "cups his ear at the other team's supporters"),
    a(
        "shush",
        T::TheirFans,
        "Shush them",
        "Finger to the lips at their end. Very likely a charge.",
        Some(75),
        "puts a finger to his lips at the other team's supporters",
    ),
    a("hurry", T::BallBoys, "Hurry them up", "Tell the ball boys to get the ball back quickly.", Some(15), "tells the ball boys to hurry up"),
    a(
        "slow",
        T::BallBoys,
        "Tell them to take their time",
        "Have a quiet word: no rush with the ball.",
        Some(25),
        "quietly tells the ball boys to take their time with the ball",
    ),
    a(
        "grab",
        T::BallBoys,
        "Grab the ball yourself",
        "Snatch the ball from a ball boy. Things can go badly wrong.",
        Some(60),
        "snatches the ball from a ball boy",
    ),
];

/// The free-words approach every target has.
const SAY: &str = "say";

fn approach(target: Target, id: &str) -> Option<Approach> {
    if id == SAY {
        return Some(Approach { id: SAY, target, label: "Say something", blurb: "Your own words.", heat: None, deed: "" });
    }
    APPROACHES.iter().find(|x| x.target == target && x.id == id).copied()
}

/// The manager's touchline record in this match.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Touch {
    pub warnings: u8,
    pub yellow: bool,
    /// Minute he was sent to the stands.
    pub sent_off: Option<u16>,
    /// Serving a touchline ban: in the stands from kick-off.
    pub banned: bool,
    /// Match clock (minutes) of the last confrontation.
    pub last: Option<f32>,
    pub log: Vec<Clash>,
}

impl Touch {
    /// Watching from the stands: no voice on the touchline.
    pub fn in_stands(&self) -> bool {
        self.banned || self.sent_off.is_some()
    }
}

/// What the officials did about it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Sanction {
    #[default]
    None,
    Warning,
    Yellow,
    /// A second yellow or a straight red: sent to the stands.
    Red,
}

/// What a confrontation changed, once capped.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Effects {
    /// Our players' mood, fire, focus (tenths).
    pub squad: [i32; 3],
    /// Theirs.
    pub them: [i32; 3],
    pub fans: i32,
    pub board: i32,
    pub rival: (i32, i32),
    pub referee: (i32, i32),
    pub headline: String,
    pub fan_post: String,
    /// A post by one of their fans.
    pub their_post: String,
}

/// One confrontation.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Clash {
    pub minute: u16,
    pub target: Target,
    pub approach: String,
    pub label: String,
    pub said: String,
    pub scene: Vec<Said>,
    pub heat: u8,
    pub sanction: Sanction,
    /// A charge waits for after the match: (fine, ban matches).
    pub charge: Option<(i64, u8)>,
    pub effects: Effects,
}

/// The manager's touchline record across the career.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Book {
    /// Competitive matches still to serve in the stands.
    pub bans_left: u8,
    /// Yellow cards this season, and the season they belong to.
    pub yellows: u8,
    pub yellow_season: i32,
    pub sent_off: u16,
    pub fines: i64,
    pub recent: Vec<Record>,
    /// Charges for words off the pitch (Kickfeed, the press), waiting to
    /// be settled with the day's business.
    pub pending: Vec<WordsCharge>,
    /// When the manager was last charged for his words, for repeat offences.
    pub word_charges: Vec<crate::date::Date>,
}

/// A charge for what the manager said or posted about the officials.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WordsCharge {
    pub what: String,
    pub fine: i64,
    pub ban: u8,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Record {
    pub fixture: u32,
    pub date: crate::date::Date,
    pub minute: u16,
    pub target: Target,
    pub label: String,
    pub sanction: Sanction,
    pub fine: i64,
    pub ban: u8,
    pub opponent: Id,
    /// The story the cameras made of it, if they caught it.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub headline: String,
}

impl Book {
    pub fn of_fixture(&self, fixture: u32) -> impl Iterator<Item = &Record> {
        self.recent.iter().filter(move |r| r.fixture == fixture)
    }
}

/// An approach as the screen offers it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Offer {
    pub id: String,
    pub label: String,
    pub blurb: String,
    /// "calm", "edgy", "heated" or "reckless"; empty for own words.
    pub risk: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TargetOffer {
    pub target: Target,
    pub label: String,
    /// Who it is, when known ("Michael Oliver", "the away end").
    pub who: String,
    pub approaches: Vec<Offer>,
}

/// What the screen shows.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct View {
    pub targets: Vec<TargetOffer>,
    pub warnings: u8,
    pub warnings_to_yellow: u8,
    pub yellow: bool,
    pub sent_off: Option<u16>,
    pub banned: bool,
    /// Why nothing can be done now, if so.
    pub blocked: Option<String>,
    /// Match minutes until the next confrontation is possible.
    pub ready_in: u16,
    /// Full cooldown length in match minutes (for the live refill meter).
    #[serde(default)]
    pub cooldown_mins: u16,
    /// Match minute of the last confrontation, if any.
    #[serde(default)]
    pub last_minute: Option<f32>,
    pub log: Vec<Clash>,
    /// Bans still to serve after this match (not counting this one).
    pub bans_left: u8,
}

fn risk_word(h: u8) -> &'static str {
    match h {
        0..=20 => "calm",
        21..=45 => "edgy",
        46..=74 => "heated",
        _ => "reckless",
    }
}

fn minute_now(session: &LiveSession) -> f32 {
    let s = session.snapshot();
    f32::from(s.minute) + f32::from(s.stoppage)
}

/// What the touchline panel shows.
pub fn view(world: &World, career: &Career, session: &LiveSession) -> View {
    let t = session.touch();
    let cd = COOLDOWN().max(0) as u16;
    let ready_in = t.last.map(|l| (l + f32::from(cd) - minute_now(session)).max(0.0).ceil() as u16).unwrap_or(0);
    let c = cast(world, career, session);
    let targets = Target::ALL
        .into_iter()
        .filter(|x| x.on())
        .map(|x| TargetOffer {
            target: x,
            label: x.label().into(),
            who: c.who(x),
            approaches: APPROACHES
                .iter()
                .filter(|p| p.target == x)
                .map(|p| Offer { id: p.id.into(), label: p.label.into(), blurb: p.blurb.into(), risk: p.heat.map(risk_word).unwrap_or("").into() })
                .chain(std::iter::once(Offer { id: SAY.into(), label: "Say something".into(), blurb: "Your own words.".into(), risk: String::new() }))
                .collect(),
        })
        .collect();
    View {
        targets,
        warnings: t.warnings,
        warnings_to_yellow: WARNINGS_TO_YELLOW().clamp(1, 5) as u8,
        yellow: t.yellow,
        sent_off: t.sent_off,
        banned: t.banned,
        blocked: check(session, None).err(),
        ready_in,
        cooldown_mins: cd,
        last_minute: t.last,
        log: t.log.clone(),
        bans_left: career.extra.touchline.bans_left.saturating_sub(u8::from(t.banned)),
    }
}

/// Whether the manager can confront `target` now (any target when `None`).
pub fn check(session: &LiveSession, target: Option<Target>) -> Result<(), String> {
    if !session.controls() {
        return Err("Only the manager does this.".into());
    }
    if session.finished() {
        return Err("The match is over.".into());
    }
    let t = session.touch();
    if t.banned {
        return Err("You are serving a touchline ban and watching from the stands.".into());
    }
    if let Some(m) = t.sent_off {
        return Err(format!("You were sent to the stands in the {m}th minute."));
    }
    if let Some(x) = target {
        if !x.on() {
            return Err("That is switched off in the Developer Studio.".into());
        }
    }
    if let Some(l) = t.last {
        let left = l + COOLDOWN() as f32 - minute_now(session);
        if left > 0.0 {
            return Err(format!("Give it a minute or two ({} more).", left.ceil() as i32));
        }
    }
    Ok(())
}

/// Who is involved.
struct Cast {
    us: String,
    them: String,
    rival_manager: Option<(Id, String)>,
    referee: Option<(Id, String, String)>,
    strictness: u8,
    fourth: Option<String>,
    gf: u8,
    ga: u8,
    minute: u16,
    kind: FixtureKind,
    rivals: bool,
    home: bool,
    occasion: String,
}

impl Cast {
    fn who(&self, t: Target) -> String {
        match t {
            Target::FourthOfficial => self.fourth.clone().unwrap_or_else(|| "the fourth official".into()),
            Target::Referee => self.referee.as_ref().map(|r| r.1.clone()).unwrap_or_else(|| "the referee".into()),
            Target::Linesman => "the assistant referee on your side".into(),
            Target::TheirManager => self.rival_manager.as_ref().map(|r| r.1.clone()).unwrap_or_else(|| "their manager".into()),
            Target::TheirBench => format!("the {} bench", self.them),
            Target::OurFans => (if self.home { "the home end" } else { "the away end" }).into(),
            Target::TheirFans => (if self.home { "the away end" } else { "the home end" }).into(),
            Target::BallBoys => "the ball boys".into(),
        }
    }
}

fn cast(world: &World, career: &Career, session: &LiveSession) -> Cast {
    let snap = session.snapshot();
    let side = session.side();
    let [home, away] = session.sheets();
    let (us, them) = if side == 0 { (home, away) } else { (away, home) };
    let fixture = session.fixture(career);
    let rival_manager = crate::career::pds::club_manager(world, them.club_id).map(|s| (s.id, crate::talk::name(world, career, Who::Staff(s.id))));
    let c = session.conditions();
    let referee = c.referee.map(|id| (id, c.referee_name.clone(), c.referee_type.clone()));
    // The fourth official: another referee from the list, the same all match.
    let pool: Vec<_> = world.referees.iter().filter(|r| Some(r.id) != c.referee).collect();
    let fourth = (!pool.is_empty()).then(|| pool[(fixture.id as usize).wrapping_mul(7) % pool.len()].person.full_name());
    Cast {
        us: us.name.clone(),
        them: them.name.clone(),
        rival_manager,
        referee,
        strictness: c.referee_strictness,
        fourth,
        gf: snap.score[side],
        ga: snap.score[1 - side],
        minute: snap.minute + snap.stoppage,
        kind: fixture.kind,
        rivals: world.club(us.club_id).is_some_and(|c| c.rival_ids.contains(&them.club_id)),
        home: side == 0,
        occasion: session.occasion().to_string(),
    }
}

/// The names that may speak in the scene.
pub fn speakers(world: &World, career: &Career, session: &LiveSession) -> Vec<String> {
    let c = cast(world, career, session);
    let mut out: Vec<String> = Vec::new();
    if let Some((_, n)) = &c.rival_manager {
        out.push(n.clone());
    }
    if let Some((_, n, _)) = &c.referee {
        out.push(n.clone());
    }
    if let Some(n) = &c.fourth {
        out.push(n.clone());
    }
    let snap = session.snapshot();
    let side = session.side() as u8;
    for p in snap.players.iter().filter(|p| p.team == side && p.on_pitch) {
        out.push(crate::talk::name(world, career, Who::Player(p.id)));
    }
    out
}

fn strict_word(s: u8) -> &'static str {
    match s {
        0..=35 => "lenient: he lets a lot go",
        36..=64 => "fairly even-tempered",
        _ => "strict: he does not stand for dissent",
    }
}

/// What the scene says the manager does, with or without an approach.
fn deed(c: &Cast, ap: &Approach) -> String {
    if ap.id == SAY {
        format!("turns to {} and speaks", c.who(ap.target))
    } else {
        ap.deed.to_string()
    }
}

/// The prompt for an AI-led confrontation.
pub fn prompt(world: &World, career: &Career, session: &LiveSession, target: Target, approach_id: &str, text: &str) -> Result<Prompt, String> {
    let ap = approach(target, approach_id).ok_or("no such approach")?;
    let c = cast(world, career, session);
    let me = crate::talk::user_title(world, career);
    let mut system = format!(
        "Scene: the touchline at {}, {} minutes played. {} {}-{} {} (from {}'s side). This match is {}.\nThe manager of {} is {me}.",
        session.stadium(),
        c.minute,
        c.us,
        c.gf,
        c.ga,
        c.them,
        c.us,
        c.occasion,
        c.us
    );
    if c.rivals {
        system.push_str(&format!(" {} are fierce rivals.", c.them));
    }
    system.push_str(if c.home { " They are at home." } else { " They are away from home." });
    if let Some((id, n)) = &c.rival_manager {
        let rel = crate::talk::relations::get(world, career, Who::Staff(*id), Who::User);
        system.push_str(&format!(
            "\nThe other manager is {n} ({}). How he sees {me}: respect {}, rivalry {}.",
            crate::talk::voice::of(world, career, Who::Staff(*id)).habit,
            rel.respect,
            rel.rivalry
        ));
        let mem = crate::talk::memory::recall(career, Who::Staff(*id), &[Who::User]);
        if !mem.is_empty() {
            system.push_str(&format!(" He remembers: {mem}"));
        }
    }
    if let Some((id, n, t)) = &c.referee {
        let rel = crate::talk::relations::get(world, career, Who::Referee(*id), Who::User);
        system.push_str(&format!("\nThe referee is {n} ({t}; {}). How he sees {me}: respect {}, trust {}.", strict_word(c.strictness), rel.respect, rel.trust));
    }
    if let Some(n) = &c.fourth {
        system.push_str(&format!(" The fourth official is {n}."));
    }
    let t = session.touch();
    if t.yellow {
        system.push_str(&format!("\n{me} has already been shown a yellow card today."));
    } else if t.warnings > 0 {
        system.push_str(&format!("\n{me} has already been warned {} today.", if t.warnings == 1 { "once" } else { "more than once" }));
    }
    let recent: Vec<String> = t.log.iter().rev().take(3).map(|x| format!("{}' {}", x.minute, x.label.to_lowercase())).collect();
    if !recent.is_empty() {
        system.push_str(&format!(" Earlier on the touchline: {}.", recent.join("; ")));
    }
    let story = super::teamtalk::match_story(world, career, session);
    if !story.is_empty() {
        system.push_str(&format!("\n{story}"));
    }
    system.push_str(&format!("\nNow {me} {}.", deed(&c, &ap)));

    let r = |k: i32| format!("-{k} to {k}");
    let mut keys = vec![format!(
        "\"our_team\": {{\"mood\": {k}, \"fire\": {k}, \"focus\": {k}}} (how {}'s players on the pitch take it, in tenths)",
        c.us,
        k = r(SQUAD())
    )];
    if target.allows(Key::Them) {
        keys.push(format!(
            "\"their_team\": {{\"mood\": {k}, \"fire\": {k}, \"focus\": {k}}} (how {}'s players take it: rattled, fired up)",
            c.them,
            k = r(THEM())
        ));
    }
    keys.push(format!("\"fan_mood\": {} (our supporters)", r(FANS())));
    keys.push(format!("\"board_confidence\": {}", r(BOARD())));
    if target.allows(Key::Rival) && c.rival_manager.is_some() {
        keys.push(format!("\"opponent_manager\": {{\"respect\": {k}, \"rivalry\": {k}}}", k = r(RIVAL())));
    }
    if target.allows(Key::Referee) && c.referee.is_some() {
        keys.push(format!("\"referee\": {{\"respect\": {k}, \"trust\": {k}}} (how the officials see {me})", k = r(REFEREE())));
    }
    keys.push("\"headline\": \"a short newspaper headline, only if the press would really pick it up, else empty\"".into());
    keys.push("\"fan_post\": \"one short social media post by one of our supporters reacting to it, or empty\"".into());
    if matches!(target, Target::TheirFans | Target::TheirManager | Target::TheirBench) {
        keys.push("\"their_fan_post\": \"one short social media post by one of their supporters, or empty\"".into());
    }
    system.push_str(&format!(
        "\nWrite what happens in one to three short lines: how the people involved react (the official, the other manager or bench, the crowd, the players nearby, as fits). \
         Use \"Narrator\" as the speaker for what people do, and a person's name for what they say. Speakers who may talk: {}. \
         Be specific to this moment, the score and these people; never generic. Never mention being an AI.\n\
         Do NOT decide any warning, card, sending-off or charge, and do not describe one: the game decides that and adds it.\n\
         Rate how heated and provocative {me} was, from what he did and said: \"heat\" 0 (perfectly calm and polite) to 100 (abusive, threatening, physical).\n\
         Then decide how it lands. Most moments change a little; big swings are for big moments. A friendly matters little.\n\
         Answer with JSON only: {{\"lines\": [{{\"speaker\": \"Name or Narrator\", \"text\": \"...\"}}], \"heat\": 0-100, \"changes\": {{{}}}}}. Use 0 or leave keys out when nothing changed.",
        speakers(world, career, session).into_iter().take(6).collect::<Vec<_>>().join(", "),
        keys.join(", ")
    ));
    let said = text.trim();
    let user = if said.is_empty() { format!("{me} {}, without a word.", deed(&c, &ap)) } else { format!("{me} {} and says: \"{said}\"", deed(&c, &ap)) };
    let tokens = prompt::estimate(&system) + prompt::estimate(&user);
    Ok(Prompt { system: crate::talk::grounding::with_rule(system), history: Vec::new(), user, tokens, big: false })
}

/// What the model changed, before the caps.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Verdict {
    pub heat: Option<f32>,
    pub squad: [f32; 3],
    pub them: [f32; 3],
    pub fans: f32,
    pub board: f32,
    pub rival: (f32, f32),
    pub referee: (f32, f32),
    pub headline: String,
    pub fan_post: String,
    pub their_post: String,
}

fn num(v: Option<&Value>) -> Option<f32> {
    match v {
        None | Some(Value::Null) => Some(0.0),
        Some(Value::Number(n)) => n.as_f64().map(|x| x as f32).filter(|x| x.is_finite()),
        Some(Value::String(s)) if s.trim().is_empty() => Some(0.0),
        Some(Value::String(s)) => s.trim().trim_start_matches('+').parse::<f32>().ok().filter(|x| x.is_finite()),
        Some(_) => None,
    }
}

fn pair(v: Option<&Value>, a: &str, b: &str) -> Option<(f32, f32)> {
    match v {
        None | Some(Value::Null) => Some((0.0, 0.0)),
        Some(Value::Object(m)) => Some((num(m.get(a))?, num(m.get(b))?)),
        Some(_) => None,
    }
}

fn triple(v: Option<&Value>) -> Option<[f32; 3]> {
    match v {
        None | Some(Value::Null) => Some([0.0; 3]),
        Some(Value::Object(m)) => Some([num(m.get("mood"))?, num(m.get("fire"))?, num(m.get("focus"))?]),
        Some(_) => None,
    }
}

fn text_of(v: Option<&Value>) -> String {
    v.and_then(Value::as_str).map(|s| s.trim().chars().take(200).collect()).unwrap_or_default()
}

/// Reads the model's answer: the scene lines and the verdict. `None` when
/// there are no readable lines (use the rules); the verdict is `None` when
/// it is broken (nothing changes, and the approach's own heat stands).
pub fn parse(raw: &str, speakers: &[String]) -> Option<(Vec<Said>, Option<Verdict>)> {
    let v = super::match_ai::json_in(raw)?;
    let mut said = Vec::new();
    for l in v.get("lines").and_then(Value::as_array).into_iter().flatten() {
        let text = l.get("text").and_then(Value::as_str).unwrap_or("").trim();
        if text.is_empty() {
            continue;
        }
        let who = l.get("speaker").and_then(Value::as_str).unwrap_or("").trim();
        let speaker =
            speakers.iter().find(|n| n.eq_ignore_ascii_case(who) || n.split_whitespace().last().is_some_and(|s| s.eq_ignore_ascii_case(who))).cloned();
        said.push(Said { speaker, text: text.chars().take(300).collect() });
        if said.len() >= 3 {
            break;
        }
    }
    if said.is_empty() {
        return None;
    }
    let verdict = (|| {
        let heat = match v.get("heat") {
            None | Some(Value::Null) => None,
            h => Some(num(h)?.clamp(0.0, 100.0)),
        };
        let ch = match v.get("changes") {
            None | Some(Value::Null) => return Some(Verdict { heat, ..Default::default() }),
            Some(Value::Object(m)) => m,
            Some(_) => return None,
        };
        Some(Verdict {
            heat,
            squad: triple(ch.get("our_team"))?,
            them: triple(ch.get("their_team"))?,
            fans: num(ch.get("fan_mood"))?,
            board: num(ch.get("board_confidence"))?,
            rival: pair(ch.get("opponent_manager"), "respect", "rivalry")?,
            referee: pair(ch.get("referee"), "respect", "trust")?,
            headline: text_of(ch.get("headline")),
            fan_post: text_of(ch.get("fan_post")),
            their_post: text_of(ch.get("their_fan_post")),
        })
    })();
    Some((said, verdict))
}

/// How heated plain words sound, for AI off: the approach's own heat moved
/// by what was said.
fn words_heat(base: u8, text: &str) -> u8 {
    let t = format!(" {} ", text.to_lowercase());
    let has = |ws: &[&str]| ws.iter().any(|w| t.contains(w));
    let mut h = i32::from(base);
    if has(&[
        " cheat",
        " disgrace",
        " joke",
        " useless",
        " idiot",
        " clown",
        " corrupt",
        " blind",
        " pathetic",
        " shut up",
        " get lost",
        " f***",
        " fuck",
        " shit",
        " bastard",
    ]) {
        h += 30;
    }
    if has(&[" never ", " always ", " how can ", " what was that", " are you serious", " wake up", " come on ref", " shocking", " embarrassing"]) {
        h += 12;
    }
    if text.contains('!') {
        h += 5;
    }
    if text.chars().filter(|c| c.is_uppercase()).count() > 12 {
        h += 10;
    }
    if has(&[" please", " sorry", " thanks", " thank you", " fair enough", " well done", " good call", " respect"]) {
        h -= 15;
    }
    h.clamp(0, 100) as u8
}

/// The game's own rules, for AI off or a model that does not answer.
pub fn classic(world: &World, career: &Career, session: &LiveSession, target: Target, approach_id: &str, text: &str) -> Result<(Vec<Said>, Verdict), String> {
    let ap = approach(target, approach_id).ok_or("no such approach")?;
    let c = cast(world, career, session);
    let heat = words_heat(ap.heat.unwrap_or(30), text);
    let hot = heat >= 50;
    let winning = c.gf > c.ga;
    let n = |s: String| Said { speaker: None, text: s };
    let who = c.who(target);
    let mut v = Verdict { heat: Some(f32::from(heat)), ..Default::default() };
    let line = match target {
        Target::FourthOfficial | Target::Linesman => {
            v.referee = if hot { (-3.0, -3.0) } else { (0.0, 0.0) };
            v.squad = if hot { [0.0, 1.0, -1.0] } else { [0.0, 0.0, 0.0] };
            if hot {
                format!("{who} holds up a hand and points him back into his area.")
            } else {
                format!("{who} listens and explains the decision.")
            }
        }
        Target::Referee => {
            v.referee = if hot { (-4.0, -4.0) } else { (0.0, -1.0) };
            v.squad = if hot { [0.0, 1.0, -1.0] } else { [0.0, 0.0, 0.0] };
            v.them = if hot { [0.0, 0.0, 1.0] } else { [0.0; 3] };
            if hot {
                format!("{who} stops and stares at the dugout. The crowd roars.")
            } else {
                format!("{who} gives a short nod and jogs on.")
            }
        }
        Target::TheirManager => {
            v.rival = if heat <= 10 {
                (2.0, -2.0)
            } else if hot {
                (-4.0, 6.0)
            } else {
                (-1.0, 3.0)
            };
            v.squad = if hot { [0.0, 1.0, 0.0] } else { [0.0; 3] };
            v.them = if heat > 10 { [0.0, 1.0, 0.0] } else { [0.0; 3] };
            if heat <= 10 {
                format!("{who} smiles back. A brief word, and both turn back to the game.")
            } else if hot {
                "Staff from both benches rush in to pull them apart.".to_string()
            } else {
                format!("{who} shakes his head and turns away, but he heard it.")
            }
        }
        Target::TheirBench => {
            v.rival = (-1.0, 3.0);
            v.them = [0.0, 1.0, -1.0];
            v.squad = [0.0, 1.0, 0.0];
            format!("{} jumps up and shouts back. The fourth official steps in between.", c.who(Target::TheirBench))
        }
        Target::OurFans if crate::talk::abuse::read(text).is_some_and(|a| a.serious()) => {
            // Swearing at your own supporters: they turn on you.
            let severe = crate::talk::abuse::read(text).is_some_and(|a| a.severe());
            v.fans = if severe { -4.0 } else { -2.0 };
            v.board = -1.0;
            v.squad = [-1.0, 0.0, -1.0];
            v.headline = format!("{} manager swears at his own fans", c.us);
            format!("{who} turns on him. Boos ring round the stand and the players glance over, unsure.")
        }
        Target::OurFans => {
            let ap_id = ap.id;
            v.fans = if ap_id == "calm" { 1.0 } else { 2.0 };
            v.squad = if ap_id == "rally" {
                [1.0, 1.0, 0.0]
            } else if ap_id == "calm" {
                [0.0, -1.0, 1.0]
            } else {
                [1.0, 0.0, 0.0]
            };
            if ap_id == "calm" {
                format!("{who} settles a little. The singing starts again, steadier.")
            } else {
                format!("{who} roars back. The noise lifts the players.")
            }
        }
        Target::TheirFans => {
            v.fans = if hot { 2.0 } else { 1.0 };
            v.them = if hot { [0.0, 1.0, 0.0] } else { [0.0; 3] };
            v.board = if hot { -1.0 } else { 0.0 };
            if hot {
                v.headline = format!("{} manager goads the {} fans", c.us, c.them);
            }
            if hot {
                format!("{who} erupts. Stewards move along the front of the stand.")
            } else if winning {
                format!("{who} boos even louder. Some of them laugh despite themselves.")
            } else {
                format!("{who} jeers.")
            }
        }
        Target::BallBoys => {
            v.referee = if ap.id == "grab" { (-3.0, -3.0) } else { (0.0, 0.0) };
            v.board = if ap.id == "grab" { -1.0 } else { 0.0 };
            if ap.id == "grab" {
                v.headline = format!("{} manager in ball boy row", c.us);
                "The ball boy holds on; there is a tussle before the ball comes free.".to_string()
            } else {
                format!("{who} glance at each other and nod.")
            }
        }
    };
    if !text.trim().is_empty() && heat >= 70 {
        v.board -= 1.0;
    }
    let weight = if c.kind == FixtureKind::Friendly {
        0.5
    } else if c.rivals || c.kind != FixtureKind::League {
        1.3
    } else {
        1.0
    };
    let s = |x: f32| (x * weight).round();
    v.fans = s(v.fans);
    v.board = s(v.board);
    v.rival = (s(v.rival.0), s(v.rival.1));
    v.referee = (s(v.referee.0), s(v.referee.1));
    if c.kind == FixtureKind::Friendly {
        v.headline.clear();
    }
    Ok((vec![n(line)], v))
}

/// The officials' response: rolled by the game from the heat, never by the
/// model.
fn roll(session: &LiveSession, c: &Cast, target: Target, heat: u8, fixture: u32) -> (Sanction, Option<(i64, u8)>) {
    let safe = SAFE_HEAT().clamp(0, 99) as f32;
    let h = f32::from(heat);
    if h <= safe {
        return (Sanction::None, None);
    }
    let t = session.touch();
    let risk = (h - safe) / (100.0 - safe);
    let strict = 0.6 + f32::from(c.strictness) / 100.0 * 0.8;
    let occasion = match c.kind {
        FixtureKind::Friendly => 0.5,
        _ if c.rivals => 1.2,
        FixtureKind::Cup | FixtureKind::Playoff => 1.1,
        FixtureKind::League => 1.0,
    };
    let previous = 1.0 + 0.35 * f32::from(t.warnings) + if t.yellow { 0.4 } else { 0.0 };
    let p = (risk * strict * occasion * previous * target.officials_see() * RISK() as f32 / 100.0).clamp(0.0, 0.95);
    let mut rng = Rng::new(hash_str(&format!("confront:{fixture}:{}:{}:{heat}", t.log.len(), c.minute)));
    let r = rng.f64() as f32;
    let mut sanction = Sanction::None;
    if r < p {
        let red = RED_SHARE().clamp(0, 100) as f32 / 100.0;
        // Reckless moments are more often a straight red.
        let red = if heat >= 85 { (red * 2.0).min(1.0) } else { red };
        sanction = if t.yellow || r < p * red { Sanction::Red } else { Sanction::Yellow };
    } else if r < p + WARN().clamp(0, 100) as f32 / 100.0 * risk.max(0.3) {
        sanction = if i32::from(t.warnings) + 1 >= WARNINGS_TO_YELLOW() {
            if t.yellow {
                Sanction::Red
            } else {
                Sanction::Yellow
            }
        } else {
            Sanction::Warning
        };
    }
    // A charge after the match, from the authorities rather than the referee.
    let mut charge = None;
    // A red card carries its own punishment; the authorities add a charge
    // for provoking the crowd, a ball boy, or a reckless moment the referee
    // let go.
    let chargeable = matches!(target, Target::TheirFans) || (target == Target::BallBoys && heat >= 50) || (heat >= 85 && sanction != Sanction::Red);
    if chargeable && c.kind != FixtureKind::Friendly && rng.chance(f64::from((risk * CHARGE() as f32 / 100.0 * RISK() as f32 / 100.0).clamp(0.0, 0.95))) {
        let ban = if heat >= 80 { BAN_CHARGE().clamp(0, 6) as u8 } else { 0 };
        charge = Some((i64::from(FINE_CHARGE().max(0)) * 1000, ban));
    }
    (sanction, charge)
}

fn sanction_line(c: &Cast, target: Target, s: Sanction, banned_now: bool) -> Option<String> {
    let by = match target {
        Target::FourthOfficial | Target::Linesman => format!("{} calls the referee over.", c.who(target).trim_start_matches("the ").to_string()),
        _ => String::new(),
    };
    let ref_name = c.referee.as_ref().map(|r| r.1.clone()).unwrap_or_else(|| "The referee".into());
    let t = match s {
        Sanction::None => return None,
        Sanction::Warning => format!("{ref_name} comes over and gives him a stern warning."),
        Sanction::Yellow => format!("{ref_name} shows him a yellow card."),
        Sanction::Red if banned_now => format!("{ref_name} shows him a second yellow and sends him to the stands."),
        Sanction::Red => format!("{ref_name} shows him a red card. He is sent to the stands."),
    };
    let t = if by.is_empty() { t } else { format!("{} {t}", capital(&by)) };
    Some(t)
}

fn capital(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
        None => String::new(),
    }
}

/// The outcome of a confrontation, for the screen.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Outcome {
    pub clash: Clash,
    /// How it landed, in words.
    pub landed: Vec<String>,
}

/// Rolls the officials' response, caps the verdict, applies the match
/// effects now and keeps the rest until the match is wrapped up.
#[allow(clippy::too_many_arguments)]
pub fn record(
    world: &World,
    career: &Career,
    session: &mut LiveSession,
    target: Target,
    approach_id: &str,
    said: &str,
    mut scene: Vec<Said>,
    v: Option<&Verdict>,
) -> Result<Outcome, String> {
    check(session, Some(target))?;
    let ap = approach(target, approach_id).ok_or("no such approach")?;
    let c = cast(world, career, session);
    let fixture = session.fixture(career).id;
    // Heat: the model's reading, kept near the approach's own; the
    // approach alone (or the words, read by the rules) when it gave none.
    let base = ap.heat.map(i32::from);
    let heat = match (v.and_then(|v| v.heat), base) {
        (Some(h), Some(b)) => (h.round() as i32).clamp(b - HEAT_SPREAD(), b + HEAT_SPREAD()),
        (Some(h), None) => h.round() as i32,
        (None, _) => i32::from(words_heat(ap.heat.unwrap_or(30), said)),
    }
    .clamp(0, 100) as u8;
    let (sanction, charge) = roll(session, &c, target, heat, fixture);

    let mut e = Effects::default();
    if let Some(v) = v {
        let k = |key: Key, want: f32, line: i32| if target.allows(key) { want.clamp(-(line as f32), line as f32).round() } else { 0.0 };
        let half = HALF() as f32;
        let names = ["mood", "fire", "focus"];
        for i in 0..3 {
            e.squad[i] = session.allow(&format!("confront:us:{}", names[i]), k(Key::Squad, v.squad[i], SQUAD()), SQUAD() as f32, half).round() as i32;
            e.them[i] = session.allow(&format!("confront:them:{}", names[i]), k(Key::Them, v.them[i], THEM()), THEM() as f32, half).round() as i32;
        }
        e.fans = session.allow_match("confront:fans", k(Key::Fans, v.fans, FANS()), FANS() as f32, FANS_TOTAL() as f32).round() as i32;
        e.board = session.allow_match("confront:board", k(Key::Board, v.board, BOARD()), BOARD() as f32, BOARD_TOTAL() as f32).round() as i32;
        if c.rival_manager.is_some() {
            e.rival = (k(Key::Rival, v.rival.0, RIVAL()) as i32, k(Key::Rival, v.rival.1, RIVAL()) as i32);
        }
        if c.referee.is_some() {
            e.referee = (k(Key::Referee, v.referee.0, REFEREE()) as i32, k(Key::Referee, v.referee.1, REFEREE()) as i32);
        }
        if c.kind != FixtureKind::Friendly {
            e.headline = v.headline.clone();
        }
        e.fan_post = v.fan_post.clone();
        if matches!(target, Target::TheirFans | Target::TheirManager | Target::TheirBench) {
            e.their_post = v.their_post.clone();
        }
    }
    // The card itself: the referee thinks a little less of him; a sending
    // off rattles his own players and makes the news.
    match sanction {
        Sanction::Yellow => {
            e.referee.1 -= 2;
        }
        Sanction::Red => {
            e.referee.1 -= 4;
            e.squad[2] -= 1;
            e.board -= 1;
            if c.kind != FixtureKind::Friendly && e.headline.is_empty() {
                e.headline = format!("{} manager sent to the stands against {}", c.us, c.them);
            }
        }
        _ => {}
    }
    // Apply the match effects now.
    let tenth = |x: i32| x as f32 / 10.0;
    if e.squad != [0; 3] {
        session.nudge(session.side(), e.squad.map(tenth))?;
    }
    if e.them != [0; 3] {
        session.nudge(1 - session.side(), e.them.map(tenth))?;
    }
    if let Some(l) = sanction_line(&c, target, sanction, session.touch().yellow) {
        scene.push(Said { speaker: None, text: l });
    }
    let clash = Clash {
        minute: c.minute,
        target,
        approach: ap.id.into(),
        label: if ap.id == SAY { format!("Words with {}", c.who(target)) } else { ap.label.into() },
        said: said.trim().chars().take(300).collect(),
        scene,
        heat,
        sanction,
        charge,
        effects: e,
    };
    let landed = words(&c, &clash);
    let now = minute_now(session);
    let mgr_name = career.profile.name().unwrap_or_else(|| "The manager".into());
    let t = session.touch_mut();
    t.last = Some(now);
    match sanction {
        Sanction::Warning => t.warnings += 1,
        Sanction::Yellow => {
            t.yellow = true;
            t.warnings = 0;
        }
        Sanction::Red => t.sent_off = Some(c.minute),
        Sanction::None => {}
    }
    t.log.push(clash.clone());
    match sanction {
        Sanction::Yellow => session.record_manager_card(false, &mgr_name),
        Sanction::Red => session.record_manager_card(true, &mgr_name),
        _ => {}
    }
    Ok(Outcome { clash, landed })
}

/// How it landed, in FM-style words (no numbers).
fn words(c: &Cast, x: &Clash) -> Vec<String> {
    let e = &x.effects;
    let mut out = Vec::new();
    match x.sanction {
        Sanction::Warning => out.push("You have been warned. Another one and it is a card.".into()),
        Sanction::Yellow => out.push("You have been booked. One more and you are in the stands.".into()),
        Sanction::Red => {
            out.push("You are sent to the stands: no more shouts or team talks from the touchline. Subs and tactics are phoned down to the bench.".into());
            if c.kind != FixtureKind::Friendly && BAN_RED() > 0 {
                out.push(format!("Expect a fine and a {}-match touchline ban.", BAN_RED()));
            }
        }
        Sanction::None => {}
    }
    let sum = |v: [i32; 3]| v[0] + v[1] + v[2];
    match sum(e.squad) {
        0 => {}
        s if s > 0 => out.push("Your players are fired up by it.".into()),
        _ => out.push("It unsettles your players.".into()),
    }
    match sum(e.them) {
        0 => {}
        s if s > 0 => out.push(format!("{} look fired up now.", c.them)),
        _ => out.push(format!("{} look rattled.", c.them)),
    }
    if e.fans > 0 {
        out.push("The fans loved it.".into());
    } else if e.fans < 0 {
        out.push("It did not go down well with the fans.".into());
    }
    if e.board < 0 {
        out.push("The board will not like this.".into());
    }
    if let Some((_, n)) = &c.rival_manager {
        if e.rival.1 >= 4 {
            out.push(format!("Things between you and {n} are getting heated."));
        } else if e.rival.0 > 0 {
            out.push(format!("{n} respects you for it."));
        }
    }
    if e.referee.0 + e.referee.1 < 0 && x.target.official() {
        out.push("The officials will remember this.".into());
    }
    if x.charge.is_some() {
        out.push("The match delegate made a note. A charge may follow.".into());
    }
    if !e.headline.is_empty() {
        out.push("The cameras caught it.".into());
    }
    if out.is_empty() {
        out.push("Nobody makes much of it.".into());
    }
    out
}

/// Whether the manager has lost his voice on the touchline: banned or sent
/// off. `at_break` is true for the dressing room at half time.
pub fn voice_blocked(session: &LiveSession, at_break: bool) -> Option<String> {
    let t = session.touch();
    if !t.in_stands() {
        return None;
    }
    if at_break && STANDS_TALKS() == 1 {
        return None;
    }
    Some(if t.banned {
        "You are serving a touchline ban and watching from the stands. Your assistant passes on what he can.".into()
    } else {
        "You were sent to the stands. Your assistant is in charge of the touchline; subs and tactics are phoned down.".into()
    })
}

/// Whether today's match starts with the manager in the stands.
pub fn banned_today(career: &Career, kind: FixtureKind) -> bool {
    career.extra.touchline.bans_left > 0 && kind != FixtureKind::Friendly
}

/// Criticising or abusing the officials in public brings a misconduct
/// charge: a fine, and a touchline ban when it is abuse or a repeat within
/// a year. Settled with the day's business ([`settle_charges`]).
pub(crate) fn charge_words(career: &mut Career, what: &str, severe: bool) {
    if !career.manages(career.club_id) {
        return;
    }
    let today = career.date;
    let b = &mut career.extra.touchline;
    b.word_charges.retain(|d| d.days_until(today) <= 365);
    let repeat = !b.word_charges.is_empty();
    b.word_charges.push(today);
    let base = i64::from(FINE_CHARGE().max(0)) * 1000;
    let fine = if severe || repeat { base * 2 } else { base };
    let ban = if severe || repeat { BAN_CHARGE().clamp(0, 6) as u8 } else { 0 };
    b.pending.push(WordsCharge { what: what.to_string(), fine, ban });
}

/// Settles the charges for words: the fine comes off the club's balance,
/// any ban is added, and the competition office writes.
pub(crate) fn settle_charges(world: &mut World, career: &mut Career) {
    let pending = std::mem::take(&mut career.extra.touchline.pending);
    for ch in pending {
        let club = career.club_id;
        if let Some(c) = world.clubs.iter_mut().find(|c| c.id == club) {
            c.finances.balance -= ch.fine;
        }
        if let Some(cs) = career.clubs.get_mut(&club) {
            cs.ledger.fees_and_bonuses += ch.fine;
        }
        let b = &mut career.extra.touchline;
        b.fines += ch.fine;
        b.bans_left = b.bans_left.saturating_add(ch.ban);
        let mut body = format!("You have been charged with misconduct for {} and fined {}.", ch.what, super::market::money(ch.fine));
        if ch.ban > 0 {
            body.push_str(&format!(" You will also serve a {}-match touchline ban.", ch.ban));
        }
        career.message("Competition office", "Misconduct charge", body.clone());
        let user = crate::talk::chat::capitalise(&crate::talk::user_title(world, career));
        super::news::club_story(&*world, career, super::news::Category::Discipline, &format!("{user} charged over comments about officials"), &body, 3);
    }
}

/// After a competitive match of the club: one match of a ban served.
pub(crate) fn serve(career: &mut Career, f: &super::Fixture) {
    if f.kind == FixtureKind::Friendly || (f.home != career.club_id && f.away != career.club_id) || !career.manages(career.club_id) {
        return;
    }
    let b = &mut career.extra.touchline;
    if b.bans_left > 0 {
        b.bans_left -= 1;
        if b.bans_left == 0 {
            career.message(
                "Competition office",
                "Touchline ban served",
                "Your touchline ban has been served. You are back in the dugout for the next match.".into(),
            );
        }
    }
}

/// Applies the confrontations when the match is wrapped up: relations,
/// fans, board, fines, bans, the papers and Kickfeed.
pub(crate) fn apply(
    world: &mut World,
    career: &mut Career,
    fixture: u32,
    opponent: Id,
    touch: Touch,
    kind: FixtureKind,
    referee: Option<Id>,
    rival_manager: Option<Id>,
) {
    use crate::career::kickfeed::{self, Author, Draft, PostKind, Tone};
    use crate::talk::memory::{self, Kind};
    if touch.log.is_empty() {
        return;
    }
    let year = career.season.year;
    let competitive = kind != FixtureKind::Friendly;
    let mut fine_total = 0i64;
    let mut ban_total = 0u8;
    let mut reasons: Vec<String> = Vec::new();
    for x in &touch.log {
        let e = &x.effects;
        if e.fans != 0 {
            career.kickfeed.fan_mood = (i32::from(career.kickfeed.fan_mood) + e.fans).clamp(-100, 100) as i8;
        }
        if e.board != 0 {
            if let Some(cs) = career.clubs.get_mut(&career.club_id) {
                cs.board_confidence = (cs.board_confidence + e.board as f32).clamp(0.0, 100.0);
            }
        }
        let feel = |v: i32| v.clamp(-5, 5) as i8;
        if let Some(m) = rival_manager {
            if e.rival != (0, 0) {
                crate::talk::relations::adjust(career, Who::Staff(m), Who::User, 0, e.rival.0, e.rival.1);
                if matches!(x.target, Target::TheirManager | Target::TheirBench) && (e.rival.1 >= 3 || e.rival.0 <= -3) {
                    memory::remember(career, Who::Staff(m), Kind::Row, &[Who::User], &x.label, feel(e.rival.0 - e.rival.1), 5);
                }
            }
        }
        if let Some(r) = referee {
            if e.referee != (0, 0) {
                crate::talk::relations::adjust(career, Who::Referee(r), Who::User, e.referee.1, e.referee.0, 0);
            }
            if x.sanction != Sanction::None || (x.target.official() && e.referee.0 + e.referee.1 <= -4) {
                memory::remember(career, Who::Referee(r), Kind::Criticism, &[Who::User], &x.label, feel(e.referee.0 + e.referee.1), 5);
            }
        }
        let mut fine = 0i64;
        let mut ban = 0u8;
        if competitive {
            if x.sanction == Sanction::Red {
                fine += i64::from(FINE_RED().max(0)) * 1000;
                ban += BAN_RED().clamp(0, 6) as u8;
                reasons.push(format!("being sent to the stands ({}')", x.minute));
            }
            if x.sanction == Sanction::Yellow {
                let b = &mut career.extra.touchline;
                if b.yellow_season != year {
                    b.yellow_season = year;
                    b.yellows = 0;
                }
                b.yellows += 1;
                let need = YELLOWS_FOR_BAN();
                if need > 0 && i32::from(b.yellows) % need == 0 {
                    ban += 1;
                    reasons.push(format!("{} yellow cards this season", b.yellows));
                }
            }
            if let Some((f, b)) = x.charge {
                fine += f;
                ban += b;
                reasons.push(format!("misconduct ({})", x.label.to_lowercase()));
            }
        }
        fine_total += fine;
        ban_total += ban;
        if !e.headline.is_empty() {
            let body = x.scene.iter().map(|s| s.text.clone()).collect::<Vec<_>>().join(" ");
            super::news::club_story(&*world, career, super::news::Category::Discipline, &e.headline, &body, if x.sanction == Sanction::Red { 4 } else { 3 });
        }
        // Players remember manager touchline meltdowns (sent off or abusing own fans).
        if x.sanction == Sanction::Red || (x.target == Target::OurFans && e.fans <= -5) {
            let mem_text = if x.target == Target::OurFans {
                "watched the boss swear at our own fans on the touchline"
            } else {
                "watched the boss get sent to the stands on the touchline"
            };
            let senior_ids: Vec<Id> = world
                .squad(career.club_id)
                .filter(|p| p.squad == crate::model::SquadRole::Senior)
                .map(|p| p.id)
                .collect();
            for pid in senior_ids {
                career.talk.shift_mood(pid, if x.target == Target::OurFans { -2 } else { -1 });
                crate::talk::relations::adjust(career, Who::Player(pid), Who::User, 0, -1, 0);
                memory::remember(career, Who::Player(pid), Kind::Row, &[Who::User], mem_text, -2, 6);
            }
            if x.target == Target::OurFans {
                super::supporters::remember(
                    career,
                    career.club_id,
                    super::supporters::TerraceKind::TouchlineClash,
                    "Manager swore at our own supporters on the touchline",
                    -7,
                    8,
                    None,
                );
            }
        }
        if !e.fan_post.is_empty() {
            let fans = kickfeed::fans_of(&*world, career, career.club_id);
            if let Some(&fan) = fans.get((fixture as usize + x.minute as usize) % fans.len().max(1)) {
                let tone = if e.fans >= 0 { Tone::Happy } else { Tone::Critical };
                kickfeed::publish(
                    &*world,
                    career,
                    Draft::new(Author::Fan(fan), PostKind::FanTalk, tone, e.fan_post.clone(), 3).topic("touchline").fixture(fixture),
                );
            }
        }
        if !e.their_post.is_empty() {
            let fans = kickfeed::fans_of(&*world, career, opponent);
            if let Some(&fan) = fans.get((fixture as usize + x.minute as usize) % fans.len().max(1)) {
                kickfeed::publish(
                    &*world,
                    career,
                    Draft::new(Author::Fan(fan), PostKind::FanTalk, Tone::Angry, e.their_post.clone(), 3).topic("touchline").fixture(fixture),
                );
            }
        }
        let b = &mut career.extra.touchline;
        b.recent.push(Record {
            fixture,
            date: career.date,
            minute: x.minute,
            target: x.target,
            label: x.label.clone(),
            sanction: x.sanction,
            fine,
            ban,
            opponent,
            headline: e.headline.clone(),
        });
        if x.sanction == Sanction::Red {
            b.sent_off += 1;
        }
    }
    let b = &mut career.extra.touchline;
    let n = b.recent.len();
    if n > 40 {
        b.recent.drain(..n - 40);
    }
    if fine_total > 0 || ban_total > 0 {
        b.bans_left = b.bans_left.saturating_add(ban_total);
        b.fines += fine_total;
        let club = career.club_id;
        if fine_total > 0 {
            if let Some(c) = world.clubs.iter_mut().find(|c| c.id == club) {
                c.finances.balance -= fine_total;
            }
            if let Some(cs) = career.clubs.get_mut(&club) {
                cs.ledger.fees_and_bonuses += fine_total;
            }
        }
        let mut body = format!("You have been punished for {}.", reasons.join(", "));
        if fine_total > 0 {
            body.push_str(&format!(" The club has been fined {}.", super::market::money(fine_total)));
        }
        if ban_total > 0 {
            body.push_str(&format!(
                " You will serve a {ban_total}-match touchline ban and watch from the stands{}.",
                if career.extra.touchline.bans_left > ban_total { ", on top of the ban you are already serving" } else { "" }
            ));
        }
        career.message("Competition office", if ban_total > 0 { "Touchline ban" } else { "Fine for touchline conduct" }, body);
    }
}

/// A press question about the touchline, if anything happened.
pub fn press_question(career: &Career, fixture: u32, them: &str) -> Option<(String, i32)> {
    let recs: Vec<&Record> = career.extra.touchline.of_fixture(fixture).collect();
    if let Some(r) = recs.iter().find(|r| r.sanction == Sanction::Red) {
        return Some((format!("You were sent to the stands in the {}th minute. Do you regret it?", r.minute), 5));
    }
    if recs.iter().any(|r| r.sanction == Sanction::Yellow) {
        return Some(("You were booked on the touchline today. Is the frustration getting to you?".into(), 3));
    }
    if let Some(r) = recs.iter().find(|r| r.target == Target::TheirFans) {
        let _ = r;
        return Some((format!("You had a go at the {them} supporters. Was that wise?"), 3));
    }
    // Anything the cameras caught is the story.
    if let Some(r) = recs.iter().find(|r| !r.headline.is_empty()) {
        let q = match r.target {
            Target::BallBoys => "The cameras caught you tussling with a ball boy. Should a manager ever put his hands on one?".to_string(),
            Target::OurFans => "You were seen having a go at your own supporters. What was that about?".to_string(),
            _ => format!("The cameras caught it all in the {}th minute. What happened there?", r.minute),
        };
        return Some((q, 4));
    }
    if recs.iter().any(|r| r.target == Target::TheirManager || r.target == Target::TheirBench) {
        return Some((format!("Things got heated between the benches with {them}. What was going on?"), 3));
    }
    if recs.iter().any(|r| r.target.official() || r.target == Target::Referee) {
        return Some(("You spent a lot of the match talking to the officials. What was bothering you?".into(), 2));
    }
    None
}

/// A short line for the assistant and prompts: the manager's discipline.
pub fn record_line(career: &Career) -> Option<String> {
    let b = &career.extra.touchline;
    let mut parts = Vec::new();
    if b.bans_left > 0 {
        parts.push(format!("serving a touchline ban ({} match{} left)", b.bans_left, if b.bans_left == 1 { "" } else { "es" }));
    }
    if b.yellow_season == career.season.year && b.yellows > 0 {
        parts.push(format!("{} touchline yellow card{} this season", b.yellows, if b.yellows == 1 { "" } else { "s" }));
    }
    if b.sent_off > 0 {
        parts.push(format!("sent to the stands {} time{} in his career", b.sent_off, if b.sent_off == 1 { "" } else { "s" }));
    }
    (!parts.is_empty()).then(|| parts.join("; "))
}

/// Sends a confrontation's effect on a side to the engine.
pub(crate) fn nudge_command(change: [f32; 3]) -> MatchCommand {
    MatchCommand::Nudge { mood: change[0], fire: change[1], focus: change[2] }
}
