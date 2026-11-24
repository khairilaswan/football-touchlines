//! At the final whistle: what the manager does on the pitch before going in.
//! Shake the other manager's hand or refuse it, have words with him, take
//! the team over to thank the crowd, celebrate in front of the fans, thank
//! the officials or go and complain to them, or walk straight down the
//! tunnel.
//!
//! With AI on, the language model writes what happens (the other manager's
//! reaction, the referee's, the crowd's) and decides how it lands, as with
//! the AI-led talks: the game says what each action may change and how far
//! (the caps here, editable in the Developer Studio), applies the verdict
//! inside them, and a verdict it cannot read changes nothing. With AI off,
//! or when the model does not answer, the game's own rules decide.
//!
//! Each action can be switched off in the Developer Studio (AI words >
//! Full-time actions). Effects wait in the match session and are applied
//! when the match is wrapped up, so leaving mid-match changes nothing.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::live::LiveSession;
use super::teamtalk::Said;
use super::{Career, FixtureKind};
use crate::model::{Id, World};
use crate::talk::prompt::{self, Prompt};
use crate::talk::Who;

crate::knobs! {
    KNOBS in "whistle", group "ai", section "Full-time actions";
    /// 1 = the action is offered at the final whistle; 0 = it is hidden.
    pub ON: [u8; 8] = [0, 1, 1, 1, 1, 1, 1, 1] => labels [
        "Shake the other manager's hand",
        "Refuse the handshake",
        "Have words with the other manager",
        "Take the team to thank the crowd",
        "Celebrate in front of the fans",
        "Thank the officials",
        "Complain to the officials",
        "Walk straight down the tunnel",
    ];
    /// Most one action can move the morale of the players who played (mood points, -100..100).
    pub SQUAD: i32 = 4 => [0, 20];
    /// Most one action can move the fans' mood (Kickfeed fan mood, -100..100).
    pub FANS: i32 = 6 => [0, 30];
    /// Most one action can move the board's confidence (0..100).
    pub BOARD: i32 = 2 => [0, 15];
    /// Most one action can move how the other manager sees you (respect and rivalry, each).
    pub RIVAL: i32 = 12 => [0, 25];
    /// Most one action can move how the referee sees you (respect and trust, each).
    pub REFEREE: i32 = 12 => [0, 25];
    /// Largest fine one action can bring, in thousands.
    pub FINE: i32 = 25 => [0, 500];
    /// Most all the actions after one match can move squad morale together.
    pub SQUAD_TOTAL: i32 = 6 => [0, 30];
    /// Most all the actions after one match can move the fans' mood together.
    pub FANS_TOTAL: i32 = 10 => [0, 50];
    /// Most all the actions after one match can move the board's confidence together.
    pub BOARD_TOTAL: i32 = 3 => [0, 20];
}

/// Something the manager can do at the final whistle.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "snake_case")]
pub enum Act {
    ShakeHands,
    RefuseHandshake,
    ConfrontManager,
    ThankCrowd,
    CelebrateFans,
    ThankOfficials,
    ComplainOfficials,
    StraightToTunnel,
}

impl Act {
    pub const ALL: [Act; 8] = [
        Act::ShakeHands,
        Act::RefuseHandshake,
        Act::ConfrontManager,
        Act::ThankCrowd,
        Act::CelebrateFans,
        Act::ThankOfficials,
        Act::ComplainOfficials,
        Act::StraightToTunnel,
    ];

    fn index(self) -> usize {
        Act::ALL.iter().position(|a| *a == self).unwrap_or(0)
    }

    /// Switched on in the Developer Studio.
    pub fn on(self) -> bool {
        ON()[self.index()] != 0
    }

    pub fn label(self) -> &'static str {
        match self {
            Act::ShakeHands => "Shake hands",
            Act::RefuseHandshake => "Refuse the handshake",
            Act::ConfrontManager => "Have words with their manager",
            Act::ThankCrowd => "Thank the crowd",
            Act::CelebrateFans => "Celebrate with the fans",
            Act::ThankOfficials => "Thank the officials",
            Act::ComplainOfficials => "Complain to the officials",
            Act::StraightToTunnel => "Straight down the tunnel",
        }
    }

    pub fn blurb(self) -> &'static str {
        match self {
            Act::ShakeHands => "Go over and shake the other manager's hand.",
            Act::RefuseHandshake => "Walk past the other manager's offered hand. He, the press and the fans will notice.",
            Act::ConfrontManager => "Go over and have a word with the other manager about something that happened.",
            Act::ThankCrowd => "Lead the players over to applaud the supporters.",
            Act::CelebrateFans => "Celebrate in front of your own fans. Their fans may not like it.",
            Act::ThankOfficials => "Shake hands with the referee and his assistants.",
            Act::ComplainOfficials => "Go to the referee and tell him what you thought of his decisions. Risks a fine.",
            Act::StraightToTunnel => "Speak to nobody and walk straight down the tunnel. Nothing else after this.",
        }
    }

    /// What the scene says the manager does.
    fn deed(self) -> &'static str {
        match self {
            Act::ShakeHands => "walks over and shakes the opposing manager's hand",
            Act::RefuseHandshake => "refuses to shake the opposing manager's offered hand and walks past him",
            Act::ConfrontManager => "goes over to the opposing manager to have words with him",
            Act::ThankCrowd => "leads his players over to applaud and thank the supporters",
            Act::CelebrateFans => "celebrates in front of his own fans",
            Act::ThankOfficials => "shakes hands with the referee and his assistants and thanks them",
            Act::ComplainOfficials => "goes straight to the referee to complain about his decisions",
            Act::StraightToTunnel => "speaks to nobody and walks straight down the tunnel",
        }
    }

    /// What the verdict may change.
    fn allows(self, k: Key) -> bool {
        use Act::*;
        match k {
            Key::Squad => !matches!(self, ShakeHands | ThankOfficials),
            Key::Fans => !matches!(self, ThankOfficials),
            Key::Board => true,
            Key::Rival => matches!(self, ShakeHands | RefuseHandshake | ConfrontManager | CelebrateFans | StraightToTunnel),
            Key::Referee => matches!(self, ThankOfficials | ComplainOfficials | StraightToTunnel),
            Key::Fine => matches!(self, ConfrontManager | CelebrateFans | ComplainOfficials),
        }
    }

    /// Actions that rule this one out once done.
    fn clashes(self, other: Act) -> bool {
        use Act::*;
        matches!(
            (self, other),
            (ShakeHands, RefuseHandshake) | (RefuseHandshake, ShakeHands) | (ThankOfficials, ComplainOfficials) | (ComplainOfficials, ThankOfficials)
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Key {
    Squad,
    Fans,
    Board,
    Rival,
    Referee,
    Fine,
}

/// What an action changes, once capped.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Effects {
    pub squad: i32,
    pub fans: i32,
    pub board: i32,
    /// How the other manager sees you: respect, rivalry.
    pub rival: (i32, i32),
    /// How the referee sees you: respect, trust.
    pub referee: (i32, i32),
    /// In money (not thousands).
    pub fine: i64,
    pub headline: String,
    pub fan_post: String,
}

/// An action taken, waiting to be applied when the match is wrapped up.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Done {
    pub act: Act,
    pub scene: Vec<Said>,
    pub effects: Effects,
    /// The other manager and the referee, as they were today.
    pub rival_manager: Option<Id>,
    pub referee: Option<Id>,
    /// What the manager said, if anything.
    pub said: String,
}

/// Recent full-time actions, for the press and the assistant.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Book {
    pub recent: Vec<Record>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Record {
    pub fixture: u32,
    pub date: crate::date::Date,
    pub act: Act,
    pub opponent: Id,
}

impl Book {
    pub fn of_fixture(&self, fixture: u32) -> impl Iterator<Item = &Record> {
        self.recent.iter().filter(move |r| r.fixture == fixture)
    }
}

/// An action as the full-time screen offers it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Offer {
    pub act: Act,
    pub label: String,
    pub blurb: String,
    /// Done already this match.
    pub done: bool,
    /// Why it cannot be done now, if so.
    pub blocked: Option<String>,
}

/// What the full-time screen shows: the actions switched on.
pub fn offers(session: &LiveSession) -> Vec<Offer> {
    Act::ALL
        .into_iter()
        .filter(|a| *a != Act::ShakeHands && a.on())
        .map(|a| Offer { act: a, label: a.label().into(), blurb: a.blurb().into(), done: session.whistle_done(a), blocked: check(session, a).err() })
        .collect()
}

/// Whether the manager can do `act` now.
pub fn check(session: &LiveSession, act: Act) -> Result<(), String> {
    if !session.controls() {
        return Err("Only the manager does this.".into());
    }
    if !session.finished() {
        return Err("The match is not over yet.".into());
    }
    if !act.on() {
        return Err("That action is switched off in the Developer Studio.".into());
    }
    if session.touch().in_stands() {
        return Err("You watched from the stands, so you are not on the pitch at the whistle.".into());
    }
    let done = session.whistle();
    if done.iter().any(|d| d.act == act) {
        return Err("Already done.".into());
    }
    if done.iter().any(|d| d.act == Act::StraightToTunnel) {
        return Err("You have already gone down the tunnel.".into());
    }
    if let Some(d) = done.iter().find(|d| act.clashes(d.act)) {
        return Err(format!("Not after you chose to {}.", d.act.label().to_lowercase()));
    }
    Ok(())
}

/// Who is involved: the other club, its manager, the referee.
struct Cast {
    us: String,
    them: String,
    rival_manager: Option<(Id, String)>,
    referee: Option<(Id, String, String)>,
    gf: u8,
    ga: u8,
    kind: FixtureKind,
    competition: String,
    rivals: bool,
    home: bool,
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
    let competition = world.competitions.iter().find(|x| x.id == fixture.competition_id).map(|x| x.name.clone()).unwrap_or_default();
    Cast {
        us: us.name.clone(),
        them: them.name.clone(),
        rival_manager,
        referee,
        gf: snap.score[side],
        ga: snap.score[1 - side],
        kind: fixture.kind,
        competition,
        rivals: world.club(us.club_id).is_some_and(|c| c.rival_ids.contains(&them.club_id)),
        home: side == 0,
    }
}

fn occasion(c: &Cast) -> String {
    match c.kind {
        FixtureKind::Friendly => "a friendly (it counts for nothing but fitness)".into(),
        FixtureKind::League => format!("a league match ({})", c.competition),
        FixtureKind::Cup => format!("a cup tie ({})", c.competition),
        FixtureKind::Playoff => format!("a play-off ({})", c.competition),
    }
}

fn fan_words(m: i8) -> &'static str {
    match m {
        i8::MIN..=-40 => "furious with the club",
        -39..=-15 => "unhappy",
        -14..=14 => "neither here nor there",
        15..=39 => "happy",
        _ => "delighted",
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
    let snap = session.snapshot();
    let side = session.side() as u8;
    for p in snap.players.iter().filter(|p| p.team == side && p.minutes > 0) {
        out.push(crate::talk::name(world, career, Who::Player(p.id)));
    }
    out
}

/// The prompt for an AI-led full-time action.
pub fn prompt(world: &World, career: &Career, session: &LiveSession, act: Act, text: &str) -> Prompt {
    let c = cast(world, career, session);
    let res = match c.gf.cmp(&c.ga) {
        std::cmp::Ordering::Greater => "won",
        std::cmp::Ordering::Less => "lost",
        std::cmp::Ordering::Equal => "drew",
    };
    let me = crate::talk::user_title(world, career);
    let story = super::teamtalk::match_story(world, career, session);
    let mut system = format!(
        "Scene: the final whistle at {}. {} {res} {}-{} against {} in {}. {story}\nThe manager of {} is {me}.",
        session.stadium(),
        c.us,
        c.gf,
        c.ga,
        c.them,
        occasion(&c),
        c.us
    );
    if c.rivals {
        system.push_str(&format!(" {} are fierce rivals.", c.them));
    }
    system.push_str(if c.home { " They are at home." } else { " They are away from home." });
    if let Some((id, n)) = &c.rival_manager {
        let rel = crate::talk::relations::get(world, career, Who::Staff(*id), Who::User);
        let mem = crate::talk::memory::recall(career, Who::Staff(*id), &[Who::User]);
        system.push_str(&format!("\nThe opposing manager is {n} ({}).", crate::talk::voice::of(world, career, Who::Staff(*id)).habit));
        system.push_str(&format!(" How he sees {me}: respect {}, rivalry {}.", rel.respect, rel.rivalry));
        if !mem.is_empty() {
            system.push_str(&format!(" He remembers: {mem}"));
        }
    }
    if let Some((_, n, t)) = &c.referee {
        system.push_str(&format!("\nThe referee is {n} ({t})."));
    }
    system.push_str(&format!("\nThe {} fans are {}.", c.us, fan_words(career.kickfeed.fan_mood)));
    let before: Vec<&str> = session.whistle().iter().map(|d| d.act.deed()).collect();
    if !before.is_empty() {
        system.push_str(&format!("\nAlready at this whistle he {}.", before.join(", then ")));
    }
    system.push_str(&format!("\nNow {me} {}.", act.deed()));

    let r = |k: i32| format!("-{k} to {k}");
    let mut keys = Vec::new();
    if act.allows(Key::Squad) {
        keys.push(format!("\"squad_morale\": {} (the players who played)", r(SQUAD())));
    }
    if act.allows(Key::Fans) {
        keys.push(format!("\"fan_mood\": {} (our supporters)", r(FANS())));
    }
    keys.push(format!("\"board_confidence\": {}", r(BOARD())));
    if act.allows(Key::Rival) && c.rival_manager.is_some() {
        keys.push(format!("\"opponent_manager\": {{\"respect\": {k}, \"rivalry\": {k}}} (how he sees {me} from now on)", k = r(RIVAL())));
    }
    if act.allows(Key::Referee) && c.referee.is_some() {
        keys.push(format!("\"referee\": {{\"respect\": {k}, \"trust\": {k}}} (how the referee sees {me})", k = r(REFEREE())));
    }
    if act.allows(Key::Fine) {
        keys.push(format!("\"fine\": 0 to {} (in thousands; only when the authorities would really charge him for it, else 0)", FINE()));
    }
    keys.push("\"headline\": \"a short newspaper headline, only if the press would really pick it up, else empty\"".into());
    keys.push("\"fan_post\": \"one short social media post by a supporter reacting to it, or empty\"".into());
    system.push_str(&format!(
        "\nWrite what happens in two to four short lines: how the people involved react (the other manager, the officials, the players, the crowd, as fits). \
         Use \"Narrator\" as the speaker for what people do, and a person's name for what they say. Speakers who may talk: {}. \
         Be specific to this match, the score and these people; never generic. Never mention being an AI.\n\
         Then decide how it lands, from the result, the occasion, the people and what was said. A friendly matters little; a derby, a cup tie or a bad defeat matters more. \
         Most actions change a little; big swings are for big moments.\n\
         Answer with JSON only: {{\"lines\": [{{\"speaker\": \"Name or Narrator\", \"text\": \"...\"}}], \"changes\": {{{}}}}}. Use 0 or leave keys out when nothing changed.",
        speakers(world, career, session).into_iter().take(6).collect::<Vec<_>>().join(", "),
        keys.join(", ")
    ));
    let said = text.trim();
    let user = if said.is_empty() { format!("{me} {}, without a word.", act.deed()) } else { format!("{me} {} and says: \"{said}\"", act.deed()) };
    let tokens = prompt::estimate(&system) + prompt::estimate(&user);
    Prompt { system: crate::talk::grounding::with_rule(system), history: Vec::new(), user, tokens, big: false }
}

/// What the model changed, before the caps.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Verdict {
    pub squad: f32,
    pub fans: f32,
    pub board: f32,
    pub rival: (f32, f32),
    pub referee: (f32, f32),
    pub fine: f32,
    pub headline: String,
    pub fan_post: String,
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

fn text_of(v: Option<&Value>) -> String {
    v.and_then(Value::as_str).map(|s| s.trim().chars().take(200).collect()).unwrap_or_default()
}

/// Reads the model's answer: the scene lines and the verdict. `None` when
/// there are no readable lines (use the rules); the verdict is `None` when
/// it is broken (nothing changes).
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
        if said.len() >= 4 {
            break;
        }
    }
    if said.is_empty() {
        return None;
    }
    let verdict = (|| {
        let ch = match v.get("changes") {
            None | Some(Value::Null) => return Some(Verdict::default()),
            Some(Value::Object(m)) => m,
            Some(_) => return None,
        };
        Some(Verdict {
            squad: num(ch.get("squad_morale"))?,
            fans: num(ch.get("fan_mood"))?,
            board: num(ch.get("board_confidence"))?,
            rival: pair(ch.get("opponent_manager"), "respect", "rivalry")?,
            referee: pair(ch.get("referee"), "respect", "trust")?,
            fine: num(ch.get("fine"))?.max(0.0),
            headline: text_of(ch.get("headline")),
            fan_post: text_of(ch.get("fan_post")),
        })
    })();
    Some((said, verdict))
}

/// The game's own rules, for AI off or a model that does not answer.
pub fn classic(world: &World, career: &Career, session: &LiveSession, act: Act) -> (Vec<Said>, Verdict) {
    let c = cast(world, career, session);
    let won = c.gf > c.ga;
    let lost = c.gf < c.ga;
    let friendly = c.kind == FixtureKind::Friendly;
    let weight = if friendly {
        0.4
    } else if c.rivals || c.kind != FixtureKind::League {
        1.5
    } else {
        1.0
    };
    let rm = c.rival_manager.as_ref().map(|r| r.1.clone()).unwrap_or_else(|| "Their manager".into());
    let rf = c.referee.as_ref().map(|r| r.1.clone()).unwrap_or_else(|| "The referee".into());
    let n = |s: &str| Said { speaker: None, text: s.to_string() };
    let mut v = Verdict::default();
    let lines = match act {
        Act::ShakeHands => {
            v.rival = (4.0, -3.0);
            vec![n(&format!("{rm} takes the hand and nods. {}", if lost { "\"Well played.\"" } else { "A brief word, and both go their way." }))]
        }
        Act::RefuseHandshake => {
            v.rival = (-8.0, 10.0);
            v.fans = if c.rivals { 2.0 } else { -1.0 };
            v.board = -1.0;
            v.headline = format!("{} manager snubs {rm} at full time", c.us);
            vec![n(&format!("{rm} is left with his hand out. The cameras catch every second of it."))]
        }
        Act::ConfrontManager => {
            v.rival = (-5.0, 8.0);
            v.squad = 1.0;
            v.board = -1.0;
            v.headline = format!("Words exchanged between the managers after {} v {}", c.us, c.them);
            vec![n(&format!("{rm} squares up for a moment before the staff step in between them."))]
        }
        Act::ThankCrowd => {
            v.fans = if lost { 2.0 } else { 3.0 };
            v.squad = 1.0;
            vec![n(if lost { "Applause comes back from the stands despite the result." } else { "The stand rises to applaud them back." })]
        }
        Act::CelebrateFans => {
            v.fans = if won { 4.0 } else { -2.0 };
            v.squad = if won { 2.0 } else { -1.0 };
            v.rival = (-3.0, 5.0);
            if won && c.rivals && !c.home {
                v.fine = (FINE() as f32 / 2.0).round();
                v.headline = format!("{} manager celebrates in front of the home fans", c.us);
            }
            vec![n(if won {
                "The away end goes wild. Some in the home crowd do not like it one bit."
            } else {
                "A few cheers, and a few puzzled faces after that result."
            })]
        }
        Act::ThankOfficials => {
            v.referee = (4.0, 3.0);
            vec![n(&format!("{rf} shakes hands and thanks him."))]
        }
        Act::ComplainOfficials => {
            v.referee = (-6.0, -6.0);
            v.squad = if lost { 1.0 } else { 0.0 };
            v.fans = if lost { 1.0 } else { 0.0 };
            v.board = -1.0;
            // A complaint after a defeat with a strict referee brings a charge.
            if lost && session.conditions().referee_strictness >= 60 {
                v.fine = (FINE() as f32 / 2.0).round();
                v.headline = format!("{} manager faces charge after confronting {rf}", c.us);
            }
            vec![n(&format!("{rf} hears him out with arms folded, then waves him away."))]
        }
        Act::StraightToTunnel => {
            v.rival = (-2.0, 2.0);
            v.squad = if lost { -1.0 } else { 0.0 };
            v.fans = if lost { -1.0 } else { 0.0 };
            vec![n("He is gone before the players have left the pitch.")]
        }
    };
    let s = |x: f32| (x * weight).round();
    v.squad = s(v.squad);
    v.fans = s(v.fans);
    v.board = s(v.board);
    v.rival = (s(v.rival.0), s(v.rival.1));
    v.referee = (s(v.referee.0), s(v.referee.1));
    if friendly {
        v.fine = 0.0;
        v.headline.clear();
    }
    (lines, v)
}

/// Caps a verdict and keeps it in the session until the match is wrapped
/// up. Returns how it landed, in words.
pub fn record(
    world: &World,
    career: &Career,
    session: &mut LiveSession,
    act: Act,
    said: &str,
    scene: Vec<Said>,
    v: Option<&Verdict>,
) -> Result<Vec<String>, String> {
    check(session, act)?;
    let c = cast(world, career, session);
    let mut e = Effects::default();
    if let Some(v) = v {
        let k = |key: Key, want: f32, line: i32| if act.allows(key) { want.clamp(-(line as f32), line as f32).round() as i32 } else { 0 };
        e.squad = session.allow("whistle:squad", k(Key::Squad, v.squad, SQUAD()) as f32, SQUAD() as f32, SQUAD_TOTAL() as f32).round() as i32;
        e.fans = session.allow("whistle:fans", k(Key::Fans, v.fans, FANS()) as f32, FANS() as f32, FANS_TOTAL() as f32).round() as i32;
        e.board = session.allow("whistle:board", k(Key::Board, v.board, BOARD()) as f32, BOARD() as f32, BOARD_TOTAL() as f32).round() as i32;
        if c.rival_manager.is_some() {
            e.rival = (k(Key::Rival, v.rival.0, RIVAL()), k(Key::Rival, v.rival.1, RIVAL()));
        }
        if c.referee.is_some() {
            e.referee = (k(Key::Referee, v.referee.0, REFEREE()), k(Key::Referee, v.referee.1, REFEREE()));
        }
        if act.allows(Key::Fine) && c.kind != FixtureKind::Friendly {
            e.fine = i64::from(v.fine.clamp(0.0, FINE() as f32).round() as i32) * 1000;
        }
        e.headline = v.headline.clone();
        e.fan_post = v.fan_post.clone();
    }
    let landed = words(&c, &e);
    session.push_whistle(Done {
        act,
        scene,
        effects: e,
        rival_manager: c.rival_manager.map(|r| r.0),
        referee: c.referee.map(|r| r.0),
        said: said.trim().chars().take(300).collect(),
    });
    Ok(landed)
}

/// How an action landed, in FM-style words (no numbers).
fn words(c: &Cast, e: &Effects) -> Vec<String> {
    let mut out = Vec::new();
    let dir = |x: i32, up: &str, down: &str| -> Option<String> {
        match x {
            0 => None,
            x if x > 0 => Some(up.to_string()),
            _ => Some(down.to_string()),
        }
    };
    out.extend(dir(e.squad, "The players liked that.", "Some of the players did not like that."));
    out.extend(dir(e.fans, "The fans loved it.", "It did not go down well with the fans."));
    out.extend(dir(e.board, "The board approves.", "The board is not impressed."));
    if let Some((_, n)) = &c.rival_manager {
        if e.rival.0 > 0 {
            out.push(format!("{n} respects you more for it."));
        } else if e.rival.0 < 0 {
            out.push(format!("{n} thinks less of you now."));
        }
        if e.rival.1 >= 5 {
            out.push(format!("Things between you and {n} have turned sour."));
        }
    }
    if let Some((_, n, _)) = &c.referee {
        if e.referee.0 + e.referee.1 > 0 {
            out.push(format!("{n} appreciated it."));
        } else if e.referee.0 + e.referee.1 < 0 {
            out.push(format!("{n} will remember this."));
        }
    }
    if e.fine > 0 {
        out.push(format!("Expect a charge: a fine of {} is likely.", super::market::money(e.fine)));
    }
    if !e.headline.is_empty() {
        out.push("The press saw it.".into());
    }
    if out.is_empty() {
        out.push("Nobody makes much of it.".into());
    }
    out
}

/// Applies the actions when the match is wrapped up.
pub(crate) fn apply(world: &mut World, career: &mut Career, fixture: u32, opponent: Id, played: &[Id], done: Vec<Done>) {
    use crate::career::kickfeed::{self, Author, Draft, PostKind, Tone};
    use crate::talk::memory::{self, Kind};
    for d in done {
        let e = &d.effects;
        if e.squad != 0 {
            played.iter().for_each(|&p| career.talk.shift_mood(p, e.squad));
        }
        if e.fans != 0 {
            career.kickfeed.fan_mood = (i32::from(career.kickfeed.fan_mood) + e.fans).clamp(-100, 100) as i8;
        }
        if e.board != 0 {
            if let Some(cs) = career.clubs.get_mut(&career.club_id) {
                cs.board_confidence = (cs.board_confidence + e.board as f32).clamp(0.0, 100.0);
            }
        }
        let feel = |x: i32| x.clamp(-5, 5) as i8;
        if let Some(m) = d.rival_manager {
            if e.rival != (0, 0) {
                crate::talk::relations::adjust(career, Who::Staff(m), Who::User, 0, e.rival.0, e.rival.1);
            }
            if matches!(d.act, Act::ShakeHands | Act::RefuseHandshake | Act::ConfrontManager | Act::CelebrateFans) {
                let kind = if e.rival.0 >= 0 && e.rival.1 <= 0 { Kind::Praise } else { Kind::Row };
                memory::remember(
                    career,
                    Who::Staff(m),
                    kind,
                    &[Who::User],
                    d.act.label(),
                    feel(e.rival.0 - e.rival.1),
                    if d.act == Act::ShakeHands { 2 } else { 6 },
                );
            }
        }
        if let Some(r) = d.referee {
            if e.referee != (0, 0) {
                crate::talk::relations::adjust(career, Who::Referee(r), Who::User, e.referee.1, e.referee.0, 0);
            }
            if matches!(d.act, Act::ThankOfficials | Act::ComplainOfficials) {
                let kind = if d.act == Act::ThankOfficials { Kind::Praise } else { Kind::Criticism };
                memory::remember(career, Who::Referee(r), kind, &[Who::User], d.act.label(), feel(e.referee.0 + e.referee.1), 5);
            }
        }
        if e.fine > 0 {
            let club = career.club_id;
            if let Some(c) = world.clubs.iter_mut().find(|c| c.id == club) {
                c.finances.balance -= e.fine;
            }
            if let Some(cs) = career.clubs.get_mut(&club) {
                cs.ledger.fees_and_bonuses += e.fine;
            }
            career.message(
                "Competition office",
                "Charge after the final whistle",
                format!(
                    "You have been charged over your conduct at the final whistle ({}). The club has been fined {}.",
                    d.act.label().to_lowercase(),
                    super::market::money(e.fine)
                ),
            );
        }
        if !e.headline.is_empty() {
            let body = d.scene.iter().map(|s| s.text.clone()).collect::<Vec<_>>().join(" ");
            super::news::club_story(&*world, career, super::news::Category::Press, &e.headline, &body, 3);
        }
        if !e.fan_post.is_empty() {
            let fans = kickfeed::fans_of(&*world, career, career.club_id);
            if let Some(&fan) = fans.get((fixture as usize) % fans.len().max(1)) {
                let tone = if e.fans >= 0 { Tone::Happy } else { Tone::Critical };
                kickfeed::publish(
                    &*world,
                    career,
                    Draft::new(Author::Fan(fan), PostKind::FanTalk, tone, e.fan_post.clone(), 3).topic("full-time").fixture(fixture),
                );
            }
        }
        let b = &mut career.extra.whistle;
        b.recent.push(Record { fixture, date: career.date, act: d.act, opponent });
        let n = b.recent.len();
        if n > 30 {
            b.recent.drain(..n - 30);
        }
    }
}

/// A press question about what the manager did at the whistle, if anything.
pub fn press_question(career: &Career, fixture: u32, them: &str) -> Option<(String, i32)> {
    let acts: Vec<Act> = career.extra.whistle.of_fixture(fixture).map(|r| r.act).collect();
    let q = |a: Act| match a {
        Act::RefuseHandshake => Some((format!("You refused to shake hands with the {them} manager. Why?"), 4)),
        Act::ConfrontManager => Some((format!("There were words with the {them} manager at the end. What was said?"), 3)),
        Act::ComplainOfficials => Some(("You went straight for the referee at full time. What was your problem with him?".to_string(), 3)),
        Act::CelebrateFans => Some((format!("Your celebrations in front of the fans upset a few people at {them}. Any regrets?"), 2)),
        Act::StraightToTunnel => Some(("You walked straight off at the final whistle. What was going through your mind?".to_string(), 2)),
        Act::ThankCrowd => Some(("You took the players over to the fans at the end. What does their backing mean?".to_string(), -1)),
        _ => None,
    };
    acts.into_iter().find_map(q)
}
