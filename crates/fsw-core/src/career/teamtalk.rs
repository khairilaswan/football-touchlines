//! Team talks in the dressing room: before kick-off, at the break and after
//! the final whistle. The manager says what he likes; the rules read the tone
//! of it and decide how it lands, and the AI (when it is on) only puts the
//! players' replies into words.

use serde::{Deserialize, Serialize};

use super::live::LiveSession;
use super::Career;
use crate::matchsim::engine::{LiveSnapshot, Shout};
use crate::model::{Id, World};
use crate::talk::prompt::{self, Prompt};
use crate::talk::{voice, Who};

/// When the talk is given.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Phase {
    PreMatch,
    HalfTime,
    FullTime,
    /// From the touchline while the ball is in play.
    InPlay,
}

impl Phase {
    fn scene(self) -> &'static str {
        match self {
            Phase::PreMatch => "just before kick-off",
            Phase::HalfTime => "at half-time",
            Phase::FullTime => "straight after the final whistle",
            Phase::InPlay => "during play, with the manager shouting from the touchline",
        }
    }
}

/// Words that give away the tone of what the manager says, strongest first
/// within each tone.
const TONES: [(Shout, &[&str]); 6] = [
    (
        Shout::CalmDown,
        &["calm", "relax", "settle", "breathe", "composure", "composed", "keep your head", "cool head", "no rash", "no silly", "stay on your feet", "patient"],
    ),
    (
        Shout::Focus,
        &[
            "focus",
            "concentrat",
            "switch on",
            "stay sharp",
            "discipline",
            "shape",
            "see it out",
            "see this out",
            "game plan",
            "job to do",
            "next game",
            "lessons",
            "details",
        ],
    ),
    (
        Shout::FireUp,
        &[
            "fire",
            "aggress",
            "fight",
            "battle",
            "intensity",
            "physical",
            "war",
            "hungry",
            "hunger",
            "get stuck",
            "passion",
            "want it more",
            "win every",
            "tackle",
        ],
    ),
    (
        Shout::DemandMore,
        &[
            "not good enough",
            "disappoint",
            "unacceptable",
            "wake up",
            "embarrass",
            "lazy",
            "sloppy",
            "pathetic",
            "rubbish",
            "terrible",
            "awful",
            "poor",
            "demand",
            "expect more",
            "more from you",
            "better than that",
            "step up",
            "shocking",
            "angry",
            "furious",
            "not acceptable",
        ],
    ),
    (
        Shout::Praise,
        &[
            "well done",
            "proud",
            "brilliant",
            "great job",
            "great work",
            "excellent",
            "fantastic",
            "superb",
            "good job",
            "keep it up",
            "outstanding",
            "magnificent",
            "class",
            "thank you",
            "thanks",
            "amazing",
            "loved",
            "great game",
            "played well",
        ],
    ),
    (
        Shout::Encourage,
        &[
            "believe",
            "you can",
            "come on",
            "chin up",
            "heads up",
            "we can",
            "don't worry",
            "dont worry",
            "unlucky",
            "go out and",
            "enjoy",
            "together",
            "trust",
            "confidence",
            "still in this",
        ],
    ),
];

/// The tone of what the manager said. Something with no clear tone counts as
/// encouragement.
pub fn read_tone(text: &str) -> Shout {
    // Swearing at the players is a rage, never encouragement.
    if crate::talk::abuse::is_abusive(text) {
        return Shout::Rage;
    }
    let t = format!(" {} ", text.to_lowercase());
    let mut best = (0usize, Shout::Encourage);
    for (shout, words) in TONES {
        let n = words.iter().filter(|w| t.contains(*w)).count();
        if n > best.0 {
            best = (n, shout);
        }
    }
    best.1
}

/// What swearing at the players costs on top of the tone (classic rules):
/// it grates with those on the pitch, and after the match it sours the
/// mood. Returns the line to show, or `None` when the words were clean.
pub fn abuse_fallout(session: &mut LiveSession, phase: Phase, player: Option<Id>, text: &str) -> Option<String> {
    let a = crate::talk::abuse::read(text).filter(|a| a.serious())?;
    let times = if a.severe() { 2 } else { 1 };
    match phase {
        Phase::FullTime => {
            session.post_mood(player, if a.severe() { -6 } else { -3 }).ok()?;
        }
        _ => {
            for _ in 0..times {
                session.command(crate::matchsim::engine::MatchCommand::Grate { player }).ok()?;
            }
        }
    }
    Some(
        match (a.severe(), player.is_some()) {
            (true, true) => "That was abuse, not a telling-off. He won't forget it.",
            (true, false) => "The language crosses a line. Some of the players are shaken, others angry.",
            (false, true) => "The swearing makes it personal. He takes it badly.",
            (false, false) => "The swearing lands badly with some of the senior players.",
        }
        .to_string(),
    )
}

/// How a talk after the match moves a player's mood (-100 to 100), and the
/// line that says how it landed. `diff` is goals for minus against.
pub fn after_match(shout: Shout, diff: i32, rating: f32, one_to_one: bool) -> (i32, &'static str) {
    let (d, line) = match shout {
        Shout::Praise if diff > 0 => (6, "The players lap up the praise."),
        Shout::Praise if diff == 0 => (2, "The players take the praise, though a draw leaves them wanting more."),
        Shout::Praise => (-3, "The praise rings hollow after a defeat."),
        Shout::Encourage if diff < 0 => (4, "Heads lift a little; they want to put it right next time."),
        Shout::Encourage => (2, "The players nod along."),
        Shout::DemandMore if diff < 0 && rating < 6.5 => (2, "The players are stung and determined to put it right."),
        Shout::DemandMore if diff < 0 => (-2, "Some players feel they gave everything and resent it."),
        Shout::DemandMore if diff == 0 => (0, "The players accept it; a draw was not enough."),
        Shout::DemandMore => (-5, "The players feel hard done by after a win."),
        Shout::Rage if diff < 0 && rating < 6.2 => (-1, "The hairdryer stings. A few needed it; most just feel humiliated."),
        Shout::Rage if diff < 0 => (-6, "The players gave what they had and won't forget being torn into like that."),
        Shout::Rage => (-10, "Raging at them after a result like that leaves the dressing room baffled and angry."),
        Shout::FireUp if diff < 0 => (1, "The dressing room is fired up for next time."),
        Shout::FireUp => (-1, "The players look puzzled by the outburst."),
        Shout::CalmDown => (1, "The players settle down."),
        Shout::Focus if diff > 0 => (2, "The players are already thinking about the next game."),
        Shout::Focus => (1, "The players take the point on board."),
    };
    (if one_to_one { d * 3 / 2 } else { d }, line)
}

/// One line of the players' reply: who said it (if a named player) and what.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Said {
    pub speaker: Option<String>,
    pub text: String,
}

/// How a player is feeling and what kind of person he is, in a few words,
/// for the prompt and for the classic replies.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Temper {
    /// Low temperament or high impulsiveness: answers back.
    HotHead,
    /// Low self-confidence or poor pressure handling: unsure of himself.
    Nervous,
    /// A leader: high leadership or the captain.
    Leader,
    /// Outgoing and chatty.
    Joker,
    /// Says little.
    Quiet,
}

pub(crate) fn temper(world: &World, career: &Career, id: Id) -> Temper {
    let Some(p) = world.player(id) else { return Temper::Quiet };
    let t = &p.hidden.personality;
    // An advanced trait that was never rolled is 0: read it as average.
    let v = |x: u8| if x == 0 { 50 } else { x };
    if dynamics_captain(world, career) == Some(id) || p.attributes.leadership >= 75 {
        Temper::Leader
    } else if v(t.temperament) < 35 || v(t.impulsiveness) > 70 {
        Temper::HotHead
    } else if v(t.self_confidence) < 35 || v(t.pressure) < 35 {
        Temper::Nervous
    } else if v(t.extroversion) >= 62 {
        Temper::Joker
    } else {
        Temper::Quiet
    }
}

pub(crate) fn dynamics_captain(world: &World, career: &Career) -> Option<Id> {
    super::dynamics::captain(world, career)
}

pub(crate) fn temper_text(t: Temper) -> &'static str {
    match t {
        Temper::HotHead => "hot-headed, answers back when stung",
        Temper::Nervous => "unsure of himself, feels the pressure",
        Temper::Leader => "a leader who speaks up for the group",
        Temper::Joker => "outgoing, the dressing-room joker",
        Temper::Quiet => "quiet, a man of few words",
    }
}

pub(crate) fn mood_text(m: i8) -> &'static str {
    match m {
        i8::MIN..=-40 => "very unhappy at the club",
        -39..=-12 => "a bit fed up",
        -11..=15 => "settled",
        16..=45 => "happy",
        _ => "flying, loving life at the club",
    }
}

/// The players who answer a talk to the whole team: the captain, the best
/// player on the day, the one who struggled most, and someone the tone is
/// likely to stir (a hot-head when he is criticised, a nervous one before a
/// big game).
pub(crate) fn speakers(world: &World, career: &Career, snap: &LiveSnapshot, side: usize, phase: Phase, tone: Shout, first: &[Id]) -> Vec<Id> {
    let mine: Vec<_> = snap.players.iter().filter(|p| usize::from(p.team) == side && (p.minutes > 0 || p.on_pitch)).collect();
    // Players the manager named answer first.
    let mut out: Vec<Id> = first.iter().copied().take(3).collect();
    if let Some(c) = dynamics_captain(world, career).filter(|c| mine.iter().any(|p| p.id == *c)) {
        out.push(c);
    }
    let mut by_rating = mine.clone();
    by_rating.sort_by(|a, b| b.rating.total_cmp(&a.rating));
    if phase != Phase::PreMatch {
        for p in by_rating.first().into_iter().chain(by_rating.last()) {
            if !out.contains(&p.id) {
                out.push(p.id);
            }
        }
    }
    let wanted = match tone {
        Shout::DemandMore | Shout::FireUp => Temper::HotHead,
        Shout::CalmDown | Shout::Encourage => Temper::Nervous,
        _ => Temper::Joker,
    };
    if let Some(p) = mine.iter().find(|p| !out.contains(&p.id) && temper(world, career, p.id) == wanted) {
        out.push(p.id);
    }
    for p in &mine {
        if out.len() >= 3 {
            break;
        }
        if !out.contains(&p.id) {
            out.push(p.id);
        }
    }
    let cap = if phase == Phase::InPlay { 2 } else { 4 };
    out.truncate(cap.max(first.len().min(3)));
    out
}

/// The match so far in a line or two: goals, cards and injuries.
pub fn match_story(world: &World, career: &Career, session: &LiveSession) -> String {
    match_story_at(world, career, session, None)
}

/// The match up to playback frame `at_frame` (or live frontier when `None`).
pub fn match_story_at(world: &World, career: &Career, session: &LiveSession, at_frame: Option<u32>) -> String {
    use crate::matchsim::EventKind;
    let [home, away] = session.sheets();
    let team = |t: u8| if t == 0 { home.short_name.as_str() } else { away.short_name.as_str() };
    let who = |id: Id| crate::talk::name(world, career, Who::Player(id));
    let mut bits = Vec::new();
    for e in session.events_until(at_frame) {
        let m = if e.stoppage > 0 { format!("{}+{}'", e.minute, e.stoppage) } else { format!("{}'", e.minute) };
        match &e.kind {
            EventKind::Goal { scorer, own_goal, penalty, .. } => {
                let how = if *own_goal {
                    " (own goal)"
                } else if *penalty {
                    " (pen)"
                } else {
                    ""
                };
                bits.push(format!("{m} goal {} {}{how}", team(e.team), who(*scorer)));
            }
            EventKind::Red { player } => bits.push(format!("{m} red card {} {}", team(e.team), who(*player))),
            EventKind::Yellow { player } => bits.push(format!("{m} booked {}", who(*player))),
            EventKind::Injury { player } => bits.push(format!("{m} injured {}", who(*player))),
            _ => {}
        }
    }
    if bits.is_empty() {
        return String::new();
    }
    let n = bits.len();
    format!("So far: {}.", bits.into_iter().skip(n.saturating_sub(10)).collect::<Vec<_>>().join("; "))
}

/// The prompt for the players' reply. `line` is how the talk landed, decided
/// by the rules; the model only words it. `history` holds earlier lines of
/// this talk (true when the players said it).
#[allow(clippy::too_many_arguments)]
pub fn build_prompt(
    world: &World,
    career: &Career,
    session: &LiveSession,
    phase: Phase,
    player: Option<Id>,
    tone: Shout,
    text: &str,
    line: &str,
    history: &[(bool, String)],
    extra: &Extra,
) -> Prompt {
    build_prompt_at_with_options(world, career, session, phase, player, tone, text, line, history, extra, None, None, None)
}

#[allow(clippy::too_many_arguments)]
pub fn build_prompt_at(
    world: &World,
    career: &Career,
    session: &LiveSession,
    phase: Phase,
    player: Option<Id>,
    tone: Shout,
    text: &str,
    line: &str,
    history: &[(bool, String)],
    extra: &Extra,
    at_frame: Option<u32>,
) -> Prompt {
    build_prompt_at_with_options(world, career, session, phase, player, tone, text, line, history, extra, None, None, at_frame)
}

#[allow(clippy::too_many_arguments)]
pub fn build_prompt_with_options(
    world: &World,
    career: &Career,
    session: &LiveSession,
    phase: Phase,
    player: Option<Id>,
    tone: Shout,
    text: &str,
    line: &str,
    history: &[(bool, String)],
    extra: &Extra,
    budget: Option<u32>,
    history_turns: Option<u32>,
) -> Prompt {
    build_prompt_at_with_options(world, career, session, phase, player, tone, text, line, history, extra, budget, history_turns, None)
}

#[allow(clippy::too_many_arguments)]
pub fn build_prompt_at_with_options(
    world: &World,
    career: &Career,
    session: &LiveSession,
    phase: Phase,
    player: Option<Id>,
    tone: Shout,
    text: &str,
    line: &str,
    history: &[(bool, String)],
    extra: &Extra,
    budget: Option<u32>,
    history_turns: Option<u32>,
    at_frame: Option<u32>,
) -> Prompt {
    let mut system = talk_scene_at(world, career, session, phase, player, tone, extra, at_frame);
    system.push_str(&format!(
        "\nHow the talk lands has already been decided: \"{line}\" Make the reactions match it. Talk like real footballers: natural, specific to this match and these names, emotional, never generic. Any action must be a brief beat in [square brackets] only — never use *asterisks* or third-person narration. No lists, no hashtags. Never repeat an earlier line. Never mention being an AI."
    ));
    finish_prompt_with_options(system, text, history, budget, history_turns)
}

/// The prompt's user line around a system text. Earlier lines of this talk
/// go into the system text as a labelled transcript, not as chat turns:
/// small models given their earlier replies as their own turns copy them
/// word for word for every new line the manager says. Respects `budget` and
/// `history_turns` so live-match 2K–4K local windows trim earlier transcript
/// lines before falling back to `fit::squeeze`.
pub(crate) fn finish_prompt_with_options(
    base_system: String,
    text: &str,
    history: &[(bool, String)],
    budget: Option<u32>,
    history_turns: Option<u32>,
) -> Prompt {
    let cap = history_turns
        .map(|n| (n as usize).min(usize::from(crate::talk::fresh::RECORD_LINES())))
        .unwrap_or_else(|| usize::from(crate::talk::fresh::RECORD_LINES()));
    let mut recent: Vec<&(bool, String)> = if cap == 0 {
        Vec::new()
    } else {
        history.iter().rev().take(cap).rev().collect()
    };
    let user = format!("The manager now says: \"{}\"", text.trim());
    let assemble = |recs: &[&(bool, String)]| {
        let mut s = base_system.clone();
        if !recs.is_empty() {
            let lines: Vec<String> = recs.iter().map(|(theirs, t)| if *theirs { format!("- {t}") } else { format!("- Manager: \"{t}\"") }).collect();
            s.push_str(&format!(
                "\nEarlier in this talk:\n{}\nThose replies have been said. React only to the manager's new words below, with new lines: never reuse an earlier reply or its opening, and react to what he means now.",
                lines.join("\n")
            ));
        }
        crate::talk::grounding::with_rule(s)
    };
    let mut system = assemble(&recent);
    if let Some(limit) = budget {
        let limit = limit.max(600);
        while prompt::estimate(&system) + prompt::estimate(&user) + 24 > limit && !recent.is_empty() {
            recent.remove(0);
            system = assemble(&recent);
        }
    }
    let tokens = prompt::estimate(&system) + prompt::estimate(&user);
    Prompt { system, history: Vec::new(), user, tokens, big: false }
}

/// The players' earlier lines in this talk (history entries they said),
/// without the "Name: " in front.
pub fn earlier_lines(history: &[(bool, String)]) -> Vec<String> {
    crate::talk::fresh::theirs(history)
}

/// True when a line is the same as (or nearly) one said before: most of
/// its words match an earlier line (see [`crate::talk::fresh`]).
pub fn is_repeat(line: &str, earlier: &[String]) -> bool {
    crate::talk::fresh::is_repeat(line, earlier)
}

/// The scene of a talk for the model: the match so far, who is listening
/// and how they answer, and how the room is listening.
#[allow(dead_code)]
pub(crate) fn talk_scene(world: &World, career: &Career, session: &LiveSession, phase: Phase, player: Option<Id>, tone: Shout, extra: &Extra) -> String {
    talk_scene_at(world, career, session, phase, player, tone, extra, None)
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn talk_scene_at(
    world: &World,
    career: &Career,
    session: &LiveSession,
    phase: Phase,
    player: Option<Id>,
    tone: Shout,
    extra: &Extra,
    at_frame: Option<u32>,
) -> String {
    let snap = session.snapshot_at(at_frame);
    let side = session.side();
    let (gf, ga) = (snap.score[side], snap.score[1 - side]);
    let [home, away] = session.sheets();
    let (us, them) = if side == 0 { (&home.name, &away.name) } else { (&away.name, &home.name) };
    let state = match phase {
        Phase::PreMatch => format!("{us} are about to play {them} at {}.", session.stadium()),
        Phase::HalfTime => format!("It is {gf}-{ga} to {us} against {them} at the break."),
        Phase::InPlay => format!("It is {gf}-{ga} to {us} against {them}, {} minutes played.", snap.minute),
        Phase::FullTime => {
            let res = if gf > ga {
                "won"
            } else if gf < ga {
                "lost"
            } else {
                "drew"
            };
            format!("{us} {res} {gf}-{ga} against {them}.")
        }
    };
    let story = if phase == Phase::PreMatch { String::new() } else { match_story_at(world, career, session, at_frame) };
    let live = |id: Id| snap.players.iter().find(|p| p.id == id);
    let form = |id: Id| {
        if phase == Phase::PreMatch {
            return String::new();
        }
        let Some(p) = live(id) else { return String::new() };
        let r = p.rating;
        let how = if r >= 7.5 {
            "excellent"
        } else if r >= 6.9 {
            "good"
        } else if r >= 6.4 {
            "average"
        } else {
            "poor"
        };
        let mut s = format!("{how} game (rating {r:.1})");
        if p.goals > 0 {
            s.push_str(&format!(", scored {}", p.goals));
        }
        if p.assists > 0 {
            s.push_str(&format!(", {} assist(s)", p.assists));
        }
        if p.yellow > 0 {
            s.push_str(", on a yellow card");
        }
        if p.fitness < 0.55 {
            s.push_str(", legs going");
        }
        if p.overdrafting {
            s.push_str(", running on empty");
        }
        s
    };
    let card = |id: Id| {
        let n = crate::talk::name(world, career, Who::Player(id));
        let pos = world.player(id).map(|p| format!("{:?}", p.position)).unwrap_or_default();
        let f = form(id);
        let f = if f.is_empty() { String::new() } else { format!("; {f}") };
        format!(
            "{n} ({pos}; {}; {}{f}; {})",
            temper_text(temper(world, career, id)),
            mood_text(career.talk.mood(id)),
            voice::of(world, career, Who::Player(id)).habit
        )
    };
    let mut system = format!(
        "Scene: the {us} {} {}. {state} {} {story}\n",
        if phase == Phase::InPlay { "touchline" } else { "dressing room" },
        phase.scene(),
        session.occasion_line()
    );
    match (phase, player) {
        (Phase::InPlay, Some(id)) => {
            system.push_str(&format!(
                "The manager shouts at {} from the touchline. You are {}.\n",
                crate::talk::name(world, career, Who::Player(id)),
                card(id)
            ));
            system.push_str("Answer as him, mid-run and out of breath: one short shout of three to ten words. You may start with a quick action in square brackets, like [thumbs up].");
        }
        (Phase::InPlay, None) => {
            system
                .push_str("The manager bellows at the whole team from the touchline. Voice one or two players on the pitch shouting back or to each other:\n");
            for id in speakers(world, career, &snap, side, phase, tone, &extra.mentioned) {
                system.push_str(&format!("- {}\n", card(id)));
            }
            system.push_str("Reply with one or two lines as 'Name: words', each a breathless shout of three to ten words. A line may start with a quick action in square brackets, like [claps hands].");
        }
        (_, Some(id)) => {
            let who = Who::Player(id);
            system.push_str(&prompt::persona(world, career, who));
            system.push_str(&super::sideline::direct_recall(career, who));
            system.push(' ');
            system.push_str(&voice::line(&voice::of(world, career, who)));
            let f = form(id);
            if !f.is_empty() {
                system.push_str(&format!(" Today: {f}."));
            }
            system.push_str(&format!(" You are {} and {}.", temper_text(temper(world, career, id)), mood_text(career.talk.mood(id))));
            system.push_str("\nThe manager takes you aside for a word. Answer in first person, as yourself, in one to three short spoken sentences. You may start with one short action in square brackets, like [looks at the floor]. React to what he actually said; if you disagree or feel hard done by, say so in your own way.");
        }
        (_, None) => {
            system.push_str("You voice the players who answer for the squad:\n");
            for id in speakers(world, career, &snap, side, phase, tone, &extra.mentioned) {
                system.push_str(&format!("- {}\n", card(id)));
            }
            system.push_str(
                "Reply with two to four of them speaking, each on its own line as 'Name: words', one or two short sentences each. They may answer each other, not only the manager: a leader rallies the others, a hot-head may push back or swear under his breath, a joker may lighten the mood, a nervous one may be quiet. Any line may start with one short action in square brackets, like [slams a bottle down].",
            );
        }
    }
    if !extra.mentioned.is_empty() && player.is_none() {
        let names: Vec<String> = extra.mentioned.iter().map(|&id| crate::talk::name(world, career, Who::Player(id))).collect();
        system.push_str(&format!("\nThe manager singles out {} by name, in front of everyone; they answer first, as themselves.", names.join(" and ")));
    }
    match extra.listening {
        Listening::Attentive => {}
        Listening::Restless => system.push_str(
            "\nThe talk has gone on a while and they are getting restless: show it in small ways (a glance at the clock, fidgeting, shorter answers).",
        ),
        Listening::TunedOut => system.push_str(
            "\nThey have stopped listening. Show it: eye-rolls, a sigh, someone cutting in to end it politely or not so politely, nobody taking it in.",
        ),
    }
    system
}

fn hash(s: &str) -> u64 {
    s.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ u64::from(b)).wrapping_mul(0x100_0000_01b3))
}

fn pick<'a>(opts: &[&'a str], h: u64, salt: u64) -> &'a str {
    opts[((h.rotate_left((salt * 13) as u32) ^ salt.wrapping_mul(0x9e37_79b9)) % opts.len() as u64) as usize]
}

/// Replies when no AI is connected: drawn from what each speaker is like,
/// the tone, the score and when the talk is, so it never reads like the same
/// canned line. `seed` varies the wording between talks.
#[allow(clippy::too_many_arguments)]
pub fn classic_reply(
    world: &World,
    career: &Career,
    session: &LiveSession,
    phase: Phase,
    player: Option<Id>,
    tone: Shout,
    landed: bool,
    seed: &str,
    extra: &Extra,
) -> Vec<Said> {
    let snap = session.snapshot();
    let side = session.side();
    let diff = i32::from(snap.score[side]) - i32::from(snap.score[1 - side]);
    let h = hash(&format!("{seed}|{}|{}", snap.frame, snap.minute));
    let ids: Vec<Id> = match player {
        Some(p) => vec![p],
        None => speakers(world, career, &snap, side, phase, tone, &extra.mentioned)
            .into_iter()
            .take(if phase == Phase::InPlay { 1 } else { 3.max(extra.mentioned.len().min(3)) })
            .collect(),
    };
    if extra.listening != Listening::Attentive && phase != Phase::InPlay {
        return ids
            .into_iter()
            .take(2)
            .enumerate()
            .map(|(k, id)| {
                let t = temper(world, career, id);
                let name = crate::talk::name(world, career, Who::Player(id));
                Said { speaker: Some(name), text: weary_line(extra.listening, t, player.is_some(), h, k as u64 + 1).to_string() }
            })
            .collect();
    }
    let mut out = Vec::new();
    for (k, id) in ids.into_iter().enumerate() {
        let t = temper(world, career, id);
        let name = crate::talk::name(world, career, Who::Player(id));
        let first = name.split_whitespace().next().unwrap_or("").to_string();
        let salt = k as u64 + 1;
        let text = if phase == Phase::InPlay { in_play_line(tone, t, h, salt) } else { room_line(phase, tone, t, diff, landed, player.is_some(), h, salt) };
        if text.is_empty() {
            continue;
        }
        out.push(Said { speaker: Some(name), text: text.replace("{first}", &first) });
    }
    out
}

fn in_play_line(tone: Shout, t: Temper, h: u64, salt: u64) -> String {
    let opts: &[&str] = match (tone, t) {
        (_, Temper::HotHead) if matches!(tone, Shout::DemandMore) => {
            &["[throws his arms up] I'm running my socks off here!", "[glares at the bench] Alright, alright!", "[shouts back] Tell them, not me!"]
        }
        (Shout::Encourage, _) => &["[claps] Come on, lads, heads up!", "[thumbs up] We're in this, keep going!", "Yes boss! Next ball's ours!"],
        (Shout::Praise, _) => &["[fist pump] Keep it going, lads!", "[grins] More of the same!", "Love it, love it, again!"],
        (Shout::DemandMore, _) => &["[nods, jaw set] Heard you, boss.", "[waves the others up] Let's go, MORE!", "Up the tempo, lads, he's right!"],
        (Shout::FireUp, _) => &["[slaps his chest] Let's have them!", "[roars] Win your battles!", "Get into them, every ball!"],
        (Shout::CalmDown, _) => &["[palms down] Easy, lads, easy.", "Keep the ball, no panic!", "[breathes] Settle, settle."],
        (Shout::Focus, _) => &["[points around] Shape, shape, everyone!", "Concentrate! Talk to each other!", "[tapping his temple] Switch on, lads!"],
        (Shout::Rage, Temper::HotHead) => &["[shouts back] Don't you speak to me like that!", "[squares up to the bench] Have a go at someone else!", "[kicks the turf] Unbelievable."],
        (Shout::Rage, _) => &["[flinches] Alright, boss, alright!", "[head down, jogs back into position]", "[shocked look at the bench]"],
    };
    pick(opts, h, salt).to_string()
}

#[allow(clippy::too_many_arguments)]
fn room_line(phase: Phase, tone: Shout, t: Temper, diff: i32, landed: bool, one_to_one: bool, h: u64, salt: u64) -> String {
    use Temper::*;
    if !landed {
        let opts: &[&str] = match t {
            Joker => &["[smirks] Heard you the first time, gaffer.", "Yeah, we've got it, boss.", "[grins] You're repeating yourself, boss."],
            HotHead => &["[rolls his eyes] Yeah.", "We heard.", "[arms folded] Fine."],
            _ => &["[nods] Understood.", "Got it, boss.", "[listens] Right."],
        };
        return pick(opts, h, salt).to_string();
    }
    let losing = diff < 0;
    let winning = diff > 0;
    let opts: &[&str] = match (phase, tone, t) {
        (Phase::PreMatch, Shout::Encourage | Shout::Praise, Leader) => &[
            "[stands up] You heard the gaffer. Nobody hides today. We go together.",
            "[claps twice] Right lads, enjoy it, but we leave everything out there.",
            "First tackle, first header, first second ball. Set the tone, lads.",
        ],
        (Phase::PreMatch, _, Nervous) => &[
            "[taps his boots, not looking up] Yeah. Yeah, I'm ready.",
            "[deep breath] Just need my first touch to be good.",
            "[quietly] Don't want to let anyone down today.",
        ],
        (Phase::PreMatch, _, Joker) => &[
            "[grins] Relax, boss, I've already scored three in my head.",
            "Kit man ironed my lucky socks. We're winning this.",
            "[bounces on his toes] Let's give the crowd something!",
        ],
        (Phase::PreMatch, Shout::FireUp | Shout::DemandMore, HotHead) => &[
            "[cracks his knuckles] Their number ten won't know what hit him.",
            "[already up] Let me at them!",
            "Oh, I'm fired up, boss. Don't worry about me.",
        ],
        (Phase::PreMatch, _, _) => {
            &["Let's go, lads. Ninety minutes, all in.", "[tightens his laces] Ready, boss.", "We've trained for this all week. Let's show it."]
        }
        (_, Shout::Praise, HotHead) if losing => {
            &["[stares] Praise? We're losing.", "[shakes his head] Don't pat us on the head, boss.", "That's not what I need to hear right now."]
        }
        (_, Shout::Praise, _) if losing => &[
            "[looks around] Doesn't feel like we've done well, boss.",
            "We'll take it, but the scoreboard says otherwise.",
            "[quietly] Appreciate it, but we're behind.",
        ],
        (_, Shout::Praise, Joker) => &[
            "[grinning] Told you lot I was the main man!",
            "Someone get that on camera, the gaffer's happy!",
            "[high-fives the bench] Proper performance that.",
        ],
        (_, Shout::Praise, Leader) => &[
            "[nods round the room] Deserved, every one of you. Now keep the standards.",
            "Well earned, lads. But nobody gets carried away.",
            "Proud of this group. Same again.",
        ],
        (_, Shout::Praise, _) => &["[smiles] Cheers, boss.", "That means a lot, gaffer.", "[nods] Good to hear."],
        (_, Shout::DemandMore, HotHead) if !losing => &[
            "[slams a bottle down] We're winning! What more do you want?",
            "[stands up] With respect, boss, I've run myself into the ground.",
            "[mutters] Unbelievable.",
        ],
        (_, Shout::DemandMore, HotHead) => {
            &["[kicks the bin] He's right. That was rubbish.", "[red-faced] I'll sort it. Give me the ball.", "[snaps] Then give me better service!"]
        }
        (_, Shout::DemandMore, Leader) => &[
            "[stands] He's right, lads. That's not us. Look at each other.",
            "No excuses. Every duel, every runner, we track. Now.",
            "[to the room] We're better than that and we know it.",
        ],
        (_, Shout::DemandMore, Nervous) => &["[head down] Sorry, boss.", "[quietly] I know. I'll do better.", "[staring at his boots] I'll fix it."],
        (_, Shout::DemandMore, Joker) => {
            &["[the smile goes] Fair. We've been half asleep.", "Alright, alright, message received.", "[clears his throat] Yeah... we deserved that one."]
        }
        (_, Shout::DemandMore, _) => &["[nods slowly] Point taken.", "We'll give you more, boss.", "Yeah. Not good enough."],
        (_, Shout::Rage, HotHead) => &[
            "[on his feet, face to face] Don't you dare talk to me like that!",
            "[throws his shirt down] Swear at me again and see what happens.",
            "[kicks the bin across the room] I'm not having that.",
        ],
        (_, Shout::Rage, Leader) if losing => &[
            "[steps between them] Alright, everyone calm down. He's angry, we've earned some of that. Now fix it.",
            "[quietly, to the others] Take it on the chin, lads. Then go and answer him.",
            "[stares at the floor, then up] Some of that was deserved. Not all of it.",
        ],
        (_, Shout::Rage, Leader) => {
            &["[stands up] With respect, boss, that's out of order.", "[jaw tight] We don't deserve that.", "[to the room] Ignore it. We know what we did."]
        }
        (_, Shout::Rage, Nervous) => &["[silent, shaking]", "[stares at the floor, close to tears]", "[barely audible] Sorry, boss."],
        (_, Shout::Rage, Joker) => &["[the smile vanishes completely]", "[says nothing for once]", "[mutters] Bit much, that."],
        (_, Shout::Rage, _) => &["[silence. Nobody looks up.]", "[a water bottle drops. Nobody picks it up.]", "[a few exchange glances]"],
        (_, Shout::FireUp, HotHead) => &["[bangs the wall] LET'S GO!", "[jumps up] They won't want to play against us.", "Every fifty-fifty is ours now!"],
        (_, Shout::FireUp, Leader) => {
            &["[roars] Come on! Second balls, lads!", "Into them. Hard but fair. Let's have it!", "[pounds his chest] This is our ground!"]
        }
        (_, Shout::FireUp, _) => &["[clapping] Come on, then!", "Yes, boss! Let's have them!", "[on his feet] Let's go!"],
        (_, Shout::CalmDown, HotHead) => &["[exhales] Alright. Alright. I'm calm.", "[jaw tight] Ref's killing us, but fine.", "[sits back down] Okay, boss."],
        (_, Shout::CalmDown, Nervous) => &["[breathes out] Thanks, gaffer. Needed that.", "[nods] Yeah. One pass at a time.", "[relaxing a little] Okay."],
        (_, Shout::CalmDown, _) => &["Heads cool, lads. Keep the ball.", "[nods] Composure. Got it.", "We're fine. Stick together."],
        (_, Shout::Focus, Leader) => {
            &["[points] Shape, distances, talk. Nobody switches off.", "Concentrate for every minute, lads. Every minute.", "Same plan. Do the basics right."]
        }
        (_, Shout::Focus, Joker) if winning => {
            &["[mock salute] Focused, boss. Totally focused.", "Eyes on the prize, lads. And on their number nine.", "[grins] Concentrating so hard it hurts."]
        }
        (_, Shout::Focus, _) => &["[nods] Switched on, boss.", "Understood. Discipline.", "Shape and focus. Yes."],
        (_, Shout::Encourage, Nervous) if losing => {
            &["[looks up for the first time] You think we can still do it?", "[quietly] Okay. Okay, I believe it.", "[wipes his face] Right. One more go."]
        }
        (_, Shout::Encourage, Leader) if losing => &[
            "[on his feet] He's right! We're still in this. One goal changes everything.",
            "Heads up, lads! Nobody's beaten us yet.",
            "[claps hard] Forty-five minutes. Let's turn it round.",
        ],
        (_, Shout::Encourage, Joker) => {
            &["[grins] I like this version of you, boss.", "See? Even the gaffer believes in us.", "[bounces up] Let's give them a show!"]
        }
        (_, Shout::Encourage, _) => &["[nods] Thanks, boss.", "We'll keep going.", "Let's go, lads."],
    };
    let mut line = pick(opts, h, salt).to_string();
    if one_to_one && matches!(t, Temper::Quiet) && salt == 1 {
        line = format!("[pause] {line}");
    }
    line
}

/// Names of the speakers for a talk to the whole team, in prompt order.
pub fn speaker_ids(world: &World, career: &Career, session: &LiveSession, phase: Phase, tone: Shout) -> Vec<Id> {
    speakers(world, career, &session.snapshot(), session.side(), phase, tone, &[])
}

/// Strips markdown `*stage directions*` from dialogue while keeping short
/// `[square bracket]` actions intact and unwrapping single-word mid-sentence
/// emphasis (e.g. `We *must* press` -> `We must press`).
pub fn strip_asterisk_actions(text: &str) -> String {
    let bytes = text.as_bytes();
    let len = bytes.len();
    let mut out = String::with_capacity(len);
    let mut i = 0;
    while i < len {
        if bytes[i] == b'*' {
            let start = i;
            let mut stars = 0;
            while i < len && bytes[i] == b'*' && stars < 2 {
                stars += 1;
                i += 1;
            }
            let content_start = i;
            let mut close = None;
            let mut j = content_start;
            while j < len {
                if bytes[j] == b'*' {
                    let mut c = 0;
                    while j + c < len && bytes[j + c] == b'*' && c < stars {
                        c += 1;
                    }
                    if c == stars {
                        close = Some((j, j + c));
                        break;
                    }
                }
                j += 1;
            }
            if let Some((content_end, after_close)) = close {
                let inner = text[content_start..content_end].trim();
                let before_empty = text[..start].trim().is_empty();
                let after_empty = text[after_close..].trim().is_empty();
                let multi_word = inner.split_whitespace().count() >= 2;
                if inner.is_empty() || before_empty || after_empty || multi_word {
                    if !out.is_empty() && !out.ends_with(char::is_whitespace) {
                        out.push(' ');
                    }
                } else {
                    out.push_str(inner);
                }
                i = after_close;
                continue;
            }
            // Unmatched asterisk: drop it.
            continue;
        }
        let ch = text[i..].chars().next().unwrap();
        out.push(ch);
        i += ch.len_utf8();
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Splits a model's answer into lines by speaker. Lines that do not start with
/// a known name are kept unattributed; the whole is capped in length.
pub fn parse_reply(text: &str, names: &[String]) -> Vec<Said> {
    let mut out = Vec::new();
    let text = crate::talk::model_text::strip_thinking(text);
    for raw in text.lines() {
        let l = raw.trim().trim_matches('"').trim();
        if l.is_empty() {
            continue;
        }
        let l = l.trim_start_matches(['-', '*', ' ']);
        let (speaker, words) = match l.split_once(':') {
            Some((who, rest)) => {
                let who = who.trim().trim_matches('*').trim();
                match names.iter().find(|n| n.eq_ignore_ascii_case(who) || n.split_whitespace().last().is_some_and(|s| s.eq_ignore_ascii_case(who))) {
                    Some(n) => (Some(n.clone()), rest.trim().trim_matches('"').trim().to_string()),
                    None => (None, l.to_string()),
                }
            }
            None => (None, l.to_string()),
        };
        let words = strip_asterisk_actions(&words);
        if !words.is_empty() {
            out.push(Said { speaker, text: words.chars().take(400).collect() });
        }
        if out.len() >= 4 {
            break;
        }
    }
    out
}

/// Names of the players who may answer, for `parse_reply`.
pub fn speaker_names(world: &World, career: &Career, session: &LiveSession, player: Option<Id>) -> Vec<String> {
    let ids: Vec<Id> = match player {
        Some(p) => vec![p],
        None => squad(session),
    };
    ids.into_iter().map(|i| crate::talk::name(world, career, Who::Player(i))).collect()
}

/// Everyone in the manager's matchday squad: starters and the bench.
pub fn squad(session: &LiveSession) -> Vec<Id> {
    let sheet = &session.sheets()[session.side()];
    sheet.starters.iter().chain(&sheet.bench).map(|p| p.id).collect()
}

// ------------------------------------------------------------------ patience, names, guests

/// More about a talk than what was said: who was named, and whether they
/// are still listening.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Extra {
    /// Players named with an @mention in a talk to the whole team.
    pub mentioned: Vec<Id>,
    pub listening: Listening,
}

/// How the room is listening, from the patience it has left.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Listening {
    #[default]
    Attentive,
    Restless,
    TunedOut,
}

crate::knobs! {
    KNOBS in "teamtalk", group "matchday", section "Team talk patience";
    /// Below this much patience the room gets restless.
    pub RESTLESS: i32 = 35;
    /// Patience a room starts with before kick-off, at half time and at full time.
    pub PATIENCE_PRE_MATCH: i32 = 100;
    pub PATIENCE_HALF_TIME: i32 = 90;
    pub PATIENCE_FULL_TIME: i32 = 80;
    /// What one line costs: to the team, one-to-one, plus 1 per this many words (up to WORDS_CAP), minus OPENING for the first line, at least MIN_COST.
    pub COST_TEAM: i32 = 18;
    pub COST_ONE_TO_ONE: i32 = 14;
    pub WORDS_PER_POINT: i32 = 4;
    pub WORDS_CAP: i32 = 20;
    pub OPENING: i32 = 8;
    pub MIN_COST: i32 = 4;
    /// Cost x (ROOM_BASE - patience/100): impatient rooms tune out sooner.
    pub ROOM_BASE: f32 = 1.5;
    /// Extra cost for a hot-head, for misreading the moment, and at the rushed half-time break.
    pub HOTHEAD_COST: f32 = 1.2;
    pub MISREAD_COST: f32 = 1.25;
    pub RUSHED_COST: f32 = 1.1;
    /// A player's patience: PATIENCE_TRAIT x his patience trait + PATIENCE_PRO x professionalism.
    pub PATIENCE_TRAIT: f32 = 0.7;
    pub PATIENCE_PRO: f32 = 0.3;
}

/// A word with a substitute before he goes on: the player mood it adds by
/// tone and temperament.
pub(crate) mod sub_word {
    crate::knobs! {
        KNOBS in "teamtalk.sub", group "matchday", section "Word before going on";
        pub ENCOURAGE_NERVOUS: f32 = 0.4;
        pub ENCOURAGE: f32 = 0.25;
        pub PRAISE_HOTHEAD_JOKER: f32 = 0.25;
        pub PRAISE: f32 = 0.2;
        pub DEMAND_NERVOUS: f32 = -0.15;
        pub DEMAND_LEADER: f32 = 0.35;
        pub DEMAND_UNHAPPY_HOTHEAD: f32 = -0.1;
        pub DEMAND_HOTHEAD: f32 = 0.3;
        pub DEMAND: f32 = 0.2;
        pub FIRE_UP_HOTHEAD: f32 = 0.3;
        pub FIRE_UP_NERVOUS: f32 = 0.1;
        pub FIRE_UP: f32 = 0.25;
        pub CALM_HOTHEAD_NERVOUS: f32 = 0.3;
        pub CALM: f32 = 0.1;
        pub FOCUS_LEADER_QUIET: f32 = 0.3;
        pub FOCUS_JOKER: f32 = 0.15;
        pub FOCUS: f32 = 0.2;
        /// Mood at or below which a hot-head takes Demand more badly.
        pub UNHAPPY_HOTHEAD_MOOD: i8 = -12;
        /// Lost for the wrong message (Calm down when losing, Fire up when 2+ ahead).
        pub WRONG_MESSAGE: f32 = 0.1;
        /// Lost by a very unhappy player (mood at or below VERY_UNHAPPY).
        pub VERY_UNHAPPY: i8 = -40;
        pub VERY_UNHAPPY_COST: f32 = 0.15;
    }
}

pub fn listening(left: i32) -> Listening {
    match left {
        i32::MIN..=0 => Listening::TunedOut,
        l if l < RESTLESS() => Listening::Restless,
        _ => Listening::Attentive,
    }
}

/// The key a talk's patience is kept under: the break and the audience.
pub fn patience_key(phase: Phase, player: Option<Id>) -> String {
    match player {
        Some(p) => format!("{phase:?}:{p}"),
        None => format!("{phase:?}:team"),
    }
}

/// Patience an audience starts a talk with: the half-time break is short,
/// and nobody wants a lecture straight after the final whistle.
pub fn patience_start(phase: Phase) -> i32 {
    match phase {
        Phase::PreMatch | Phase::InPlay => PATIENCE_PRE_MATCH(),
        Phase::HalfTime => PATIENCE_HALF_TIME(),
        Phase::FullTime => PATIENCE_FULL_TIME(),
    }
}

/// How patient a player is by nature, 0 to 100 (50 when never rolled).
fn patient(world: &World, id: Id) -> f32 {
    let Some(p) = world.player(id) else { return 50.0 };
    let t = &p.hidden.personality;
    let v = |x: u8| if x == 0 { 50.0 } else { f32::from(x) };
    // Patience itself, softened by professionalism (pros listen even when bored).
    PATIENCE_TRAIT() * v(t.patience) + PATIENCE_PRO() * v(t.professionalism)
}

/// What one more thing said costs the audience's patience: more for a long
/// speech, less for the opening words, more for an impatient room or a
/// hot-head, and more when the talk misreads the moment (praise in defeat).
#[allow(clippy::too_many_arguments)]
pub fn patience_cost(world: &World, career: &Career, session: &LiveSession, phase: Phase, player: Option<Id>, text: &str, first: bool, tone: Shout) -> i32 {
    let words = text.split_whitespace().count() as i32;
    let base = if player.is_some() { COST_ONE_TO_ONE() } else { COST_TEAM() } + (words / WORDS_PER_POINT().max(1)).min(WORDS_CAP())
        - if first { OPENING() } else { 0 };
    let (calm, hot) = match player {
        Some(p) => (patient(world, p), temper(world, career, p) == Temper::HotHead),
        None => {
            let snap = session.snapshot();
            let ids: Vec<Id> = snap.players.iter().filter(|p| usize::from(p.team) == session.side() && (p.on_pitch || p.minutes > 0)).map(|p| p.id).collect();
            let avg = if ids.is_empty() { 50.0 } else { ids.iter().map(|&i| patient(world, i)).sum::<f32>() / ids.len() as f32 };
            (avg, false)
        }
    };
    let snap = session.snapshot();
    let side = session.side();
    let diff = i32::from(snap.score[side]) - i32::from(snap.score[1 - side]);
    let misread = matches!((tone, diff.signum()), (Shout::Praise, -1) | (Shout::DemandMore, 1));
    let rushed = if phase == Phase::HalfTime { RUSHED_COST() } else { 1.0 };
    let factor = (ROOM_BASE() - calm / 100.0) * if hot { HOTHEAD_COST() } else { 1.0 } * if misread { MISREAD_COST() } else { 1.0 } * rushed;
    ((base.max(MIN_COST()) as f32) * factor).round() as i32
}

/// What the players say when the talk has gone on too long.
fn weary_line(l: Listening, t: Temper, one_to_one: bool, h: u64, salt: u64) -> &'static str {
    use Temper::*;
    let opts: &[&str] = match (l, t) {
        (Listening::Restless, Leader) => &[
            "[glances at the clock] We've got the message, gaffer.",
            "[nods] Understood. Let's get on with it.",
            "[half standing] Right, lads, you heard him.",
        ],
        (Listening::Restless, HotHead) => &["[drumming his fingers] Yeah.", "[sighs loudly] Got it.", "[already retying his laces] Mm."],
        (Listening::Restless, Joker) => {
            &["[whispering to a teammate] Is this the extended version?", "[checks an imaginary watch] Sure thing, boss.", "[stifles a yawn] Inspiring."]
        }
        (Listening::Restless, Nervous) => &["[fidgeting] Okay.", "[nods quickly] Yes, boss.", "[eyes on the door] Right."],
        (Listening::Restless, Quiet) => &["[nods]", "[looks at the floor] Okay.", "Mm."],
        (_, Leader) if one_to_one => {
            &["[holds a hand up] Boss, I've got it. Honestly.", "With respect, I heard you the first time.", "[firmly] Let me go and show you."]
        }
        (_, Leader) => {
            &["[stands up] Lads, the gaffer's said it all. Out we go.", "[cuts in] Boss, we're good. Let's go.", "[claps once] Enough talking. Out there."]
        }
        (_, HotHead) => &["[rolls his eyes] Are we done?", "[mutters] Unbelievable, this.", "[stands and walks to the door] Yeah, yeah."],
        (_, Joker) => &["[slumps theatrically] Wake me up when it's kick-off.", "[to the room] Anyone else lose track around minute ten?", "[mock snore]"],
        (_, Nervous) => &["[staring at the clock, saying nothing]", "[quietly] Can we just go?", "[shifts in his seat] Okay... okay."],
        (_, Quiet) => &["[stares at the wall]", "[says nothing]", "[shrugs]"],
    };
    pick(opts, h, salt)
}

/// The players named with an @mention in what was said, from the
/// manager's matchday squad only. Only real mentions count: a name typed
/// without picking it is just words.
pub fn mentioned(world: &World, career: &Career, session: &LiveSession, text: &str) -> Vec<Id> {
    let squad = squad(session);
    let mut out = Vec::new();
    for m in crate::talk::mentions::parse(world, career, text) {
        if let Some(Who::Player(id)) = m.who() {
            if squad.contains(&id) && !out.contains(&id) {
                out.push(id);
            }
        }
    }
    out
}

/// How a word before coming on lands with a substitute (-0.5 to 0.6), by
/// what was said, who he is, how he feels and the score.
pub fn brief_lift(world: &World, career: &Career, session: &LiveSession, player: Id, shout: Shout) -> f32 {
    let t = temper(world, career, player);
    let snap = session.snapshot();
    let side = session.side();
    let diff = i32::from(snap.score[side]) - i32::from(snap.score[1 - side]);
    let mut lift: f32 = match (shout, t) {
        (Shout::Encourage, Temper::Nervous) => sub_word::ENCOURAGE_NERVOUS(),
        (Shout::Encourage, _) => sub_word::ENCOURAGE(),
        (Shout::Praise, Temper::HotHead | Temper::Joker) => sub_word::PRAISE_HOTHEAD_JOKER(),
        (Shout::Praise, _) => sub_word::PRAISE(),
        (Shout::DemandMore, Temper::Nervous) => sub_word::DEMAND_NERVOUS(),
        (Shout::DemandMore, Temper::Leader) => sub_word::DEMAND_LEADER(),
        (Shout::DemandMore, Temper::HotHead) if career.talk.mood(player) < sub_word::UNHAPPY_HOTHEAD_MOOD() => sub_word::DEMAND_UNHAPPY_HOTHEAD(),
        (Shout::DemandMore, Temper::HotHead) => sub_word::DEMAND_HOTHEAD(),
        (Shout::DemandMore, _) => sub_word::DEMAND(),
        (Shout::FireUp, Temper::HotHead) => sub_word::FIRE_UP_HOTHEAD(),
        (Shout::FireUp, Temper::Nervous) => sub_word::FIRE_UP_NERVOUS(),
        (Shout::FireUp, _) => sub_word::FIRE_UP(),
        (Shout::CalmDown, Temper::HotHead | Temper::Nervous) => sub_word::CALM_HOTHEAD_NERVOUS(),
        (Shout::CalmDown, _) => sub_word::CALM(),
        (Shout::Focus, Temper::Leader | Temper::Quiet) => sub_word::FOCUS_LEADER_QUIET(),
        (Shout::Focus, Temper::Joker) => sub_word::FOCUS_JOKER(),
        (Shout::Focus, _) => sub_word::FOCUS(),
        (Shout::Rage, Temper::Leader) => sub_word::DEMAND_NERVOUS(),
        (Shout::Rage, _) => 2.0 * sub_word::DEMAND_NERVOUS(),
    };
    // Telling him to see a lead out when you are behind, or to go and win
    // it when you are ahead, confuses him.
    if (shout == Shout::CalmDown && diff < 0) || (shout == Shout::FireUp && diff > 1) {
        lift -= sub_word::WRONG_MESSAGE();
    }
    if career.talk.mood(player) <= sub_word::VERY_UNHAPPY() {
        lift -= sub_word::VERY_UNHAPPY_COST();
    }
    lift.clamp(-0.5, 0.6)
}

/// Someone the manager can ask to speak to the team.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct GuestOption {
    pub who: Who,
    pub name: String,
    pub role: String,
    /// What to expect from him.
    pub tip: String,
}

/// The people who could speak to the team: the captain, the other leaders
/// in the squad, the assistant manager and a first-team coach.
pub fn guest_options(world: &World, career: &Career, session: &LiveSession) -> Vec<GuestOption> {
    let mut out = Vec::new();
    let captain = dynamics_captain(world, career);
    let squad = squad(session);
    let mut players: Vec<Id> = squad.clone();
    players.sort_by_key(|&id| std::cmp::Reverse((Some(id) == captain, world.player(id).map(|p| p.attributes.leadership).unwrap_or(0))));
    for id in players.into_iter().take(3) {
        let Some(p) = world.player(id) else { continue };
        if Some(id) != captain && p.attributes.leadership < 60 && !out.is_empty() {
            continue;
        }
        let t = temper(world, career, id);
        let role = if Some(id) == captain { "Captain".to_string() } else { "Senior player".to_string() };
        out.push(GuestOption {
            who: Who::Player(id),
            name: crate::talk::name(world, career, Who::Player(id)),
            role,
            tip: format!("Leadership {}; {}.", p.attributes.leadership, temper_text(t)),
        });
    }
    use crate::model::StaffRole;
    for role in [StaffRole::AssistantManager, StaffRole::Coach] {
        let best = world
            .club_staff(career.club_id)
            .filter(|s| s.role == role)
            .max_by_key(|s| u16::from(s.attributes.motivation) + u16::from(s.attributes.man_management));
        if let Some(s) = best {
            out.push(GuestOption {
                who: Who::Staff(s.id),
                name: crate::talk::name(world, career, Who::Staff(s.id)),
                role: role.title().to_string(),
                tip: format!("Motivating {}, man management {}.", s.attributes.motivation, s.attributes.man_management),
            });
        }
    }
    out
}

/// What someone else's speech to the team will be: its tone, how much it
/// carries, the words when no AI is connected, and how it lands.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Guest {
    pub who: Who,
    pub name: String,
    pub tone: Shout,
    /// 0.15 to 1: how much the room listens to him.
    pub power: f32,
    pub speech: String,
    pub line: String,
}

/// Decides the speech from who is speaking, the score and the moment.
pub fn guest(world: &World, career: &Career, session: &LiveSession, phase: Phase, who: Who) -> Result<Guest, String> {
    if phase == Phase::InPlay {
        return Err("nobody gives a speech while the ball is in play".into());
    }
    if !guest_options(world, career, session).iter().any(|g| g.who == who) {
        return Err("he cannot speak to the team now".into());
    }
    let snap = session.snapshot();
    let side = session.side();
    let diff = i32::from(snap.score[side]) - i32::from(snap.score[1 - side]);
    let name = crate::talk::name(world, career, who);
    let v = |x: u8| if x == 0 { 50 } else { x };
    let (tone, power, staff) = match who {
        Who::Player(id) => {
            let p = world.player(id).ok_or("unknown player")?;
            let t = temper(world, career, id);
            let pers = &p.hidden.personality;
            let tone = match (phase, t, diff.signum()) {
                (Phase::PreMatch, Temper::Nervous | Temper::Joker, _) => Shout::Encourage,
                (Phase::PreMatch, Temper::Quiet, _) => Shout::Focus,
                (Phase::PreMatch, _, _) => Shout::FireUp,
                (Phase::FullTime, _, 1) => Shout::Praise,
                (Phase::FullTime, _, -1) if v(pers.professionalism) >= 60 => Shout::DemandMore,
                (Phase::FullTime, _, -1) => Shout::Encourage,
                (Phase::FullTime, _, _) => Shout::Focus,
                (_, Temper::HotHead, _) => Shout::FireUp,
                (_, Temper::Nervous | Temper::Joker, _) => Shout::Encourage,
                (_, _, -1) if v(pers.temperament) < 50 => Shout::DemandMore,
                (_, _, -1) => Shout::Encourage,
                (_, _, 0) => Shout::FireUp,
                _ => Shout::Focus,
            };
            let lead = f32::from(p.attributes.leadership) / 100.0;
            let mut power = 0.2 + 0.6 * lead + if dynamics_captain(world, career) == Some(id) { 0.15 } else { 0.0 };
            if career.talk.mood(id) > 15 {
                power += 0.05;
            }
            if t == Temper::Nervous {
                power *= 0.6;
            }
            (tone, power, false)
        }
        Who::Staff(id) => {
            let s = world.staff.iter().find(|s| s.id == id).ok_or("unknown staff member")?;
            let (a, pers) = (&s.attributes, &s.personality);
            let tone = match (phase, diff.signum()) {
                (Phase::FullTime, 1) => Shout::Praise,
                (_, -1) if a.discipline >= 65 || v(pers.temperament) < 40 => Shout::DemandMore,
                (_, -1) if a.motivation >= 55 => Shout::Encourage,
                (_, -1) => Shout::Focus,
                (Phase::PreMatch, _) if v(pers.empathy) >= 60 => Shout::Encourage,
                (Phase::PreMatch, _) | (_, 0) if v(pers.competitiveness) >= 60 => Shout::FireUp,
                _ => Shout::Focus,
            };
            let power = 0.1 + 0.7 * (f32::from(a.motivation) + f32::from(a.man_management)) / 200.0 + 0.2 * f32::from(s.reputation) / 100.0;
            (tone, power, true)
        }
        _ => return Err("only a player or a coach can speak to the team".into()),
    };
    let power = power.clamp(0.15, 1.0);
    let first = name.split_whitespace().next().unwrap_or("").to_string();
    let h = hash(&format!("{}|{}|{:?}", who.key(), snap.frame, phase));
    let speech = guest_speech(tone, staff, diff, h).to_string();
    let line = if power >= 0.7 {
        format!("{first}'s words hit home; the room is with him.")
    } else if power >= 0.4 {
        format!("The players listen to {first}.")
    } else {
        format!("{first}'s words do not carry much weight in this room.")
    };
    Ok(Guest { who, name, tone, power, speech, line })
}

fn guest_speech(tone: Shout, staff: bool, diff: i32, h: u64) -> &'static str {
    // A guest never rages: someone sent in to speak demands more instead.
    let tone = if tone == Shout::Rage { Shout::DemandMore } else { tone };
    let opts: &[&str] = match (tone, staff) {
        (Shout::FireUp, false) => &[
            "[on his feet] Listen. Every tackle, every header, every second ball is ours. Nobody hides.",
            "[slaps the wall] I'm not losing this. Are you? Then show it from the first whistle.",
            "Look around this room. These are your mates. Fight for them out there.",
        ],
        (Shout::FireUp, true) => &[
            "[steps forward] They think they can bully us. Show them they've got the wrong team.",
            "Intensity, lads. First to everything. Make them hate playing us.",
            "[claps hard] I want to hear you out there. Talk, fight, win your battles.",
        ],
        (Shout::DemandMore, false) if diff < 0 => &[
            "[stands up] That's not us. I include myself. We've got forty-five minutes to fix it.",
            "[looks round the room] Some of us are hiding. Stop it. Want the ball.",
            "We're better than this and everybody in here knows it. Prove it.",
        ],
        (Shout::DemandMore, false) => &[
            "[arms folded] We can't switch off like that. Not again.",
            "Standards, lads. That wasn't good enough and we all know it.",
            "Nobody gets comfortable. More from all of us, me first.",
        ],
        (Shout::DemandMore, true) => &[
            "[calm but firm] What we did out there is not what we trained. Do your jobs.",
            "Too many of you are waiting for someone else to do it. It starts with you.",
            "[points at the board] Distances, lads. We're too far apart. Fix it.",
        ],
        (Shout::Encourage, false) => &[
            "[claps] Heads up. One goal changes everything. We stick together.",
            "Nobody drops their head in here. We go again, together.",
            "[quietly, to the room] I believe in this group. Let's go and show it.",
        ],
        (Shout::Encourage, true) => &[
            "You're doing the right things. Keep doing them and it'll come.",
            "[smiles] I've seen you do this in training a hundred times. Trust it.",
            "Stay brave on the ball. The chances will come.",
        ],
        (Shout::Praise, false) => &[
            "[grinning] Proud of every one of you. Enjoy it, then we go again.",
            "That's what we can do when we work for each other. Remember that feeling.",
            "[hugging the nearest teammate] Brilliant. All of you. Brilliant.",
        ],
        (Shout::Praise, true) => &[
            "That's the best we've done what we work on all week. Well done.",
            "[nodding] Every one of you stuck to the plan. That's why we won.",
            "Proper performance. Enjoy tonight, recover well.",
        ],
        (Shout::Focus, false) => &[
            "Concentrate for every minute. No silly fouls, no switching off.",
            "[calmly] Same again. Do the simple things right and keep talking.",
            "We stay in our shape and we see this through.",
        ],
        (Shout::Focus, true) => &[
            "Keep the shape. Compact when we lose it, patient when we have it.",
            "[at the board] Nothing changes. Discipline, distances, concentration.",
            "Two things: stay compact, and switch on at set pieces.",
        ],
        (Shout::CalmDown, _) => {
            &["[palms down] Breathe. We're fine. Keep the ball and stay calm.", "No more cards. Heads cool.", "[quietly] Settle. Play our game."]
        }
        (Shout::Rage, _) => &["That's not good enough, and everybody in here knows it."],
    };
    pick(opts, h, 1)
}

/// The prompt for someone else's speech and the room's answer.
pub fn guest_prompt(world: &World, career: &Career, session: &LiveSession, phase: Phase, g: &Guest) -> Prompt {
    let snap = session.snapshot();
    let side = session.side();
    let (gf, ga) = (snap.score[side], snap.score[1 - side]);
    let [home, away] = session.sheets();
    let (us, them) = if side == 0 { (&home.name, &away.name) } else { (&away.name, &home.name) };
    let story = if phase == Phase::PreMatch { String::new() } else { match_story(world, career, session) };
    let match_state = if phase == Phase::PreMatch {
        format!("{us} are about to play {them} at {}.", session.stadium())
    } else {
        format!("against {them}; the score is {gf}-{ga}.")
    };
    let mut system = format!(
        "Scene: the {us} dressing room {}, {match_state} {} {story}\nThe manager has asked {} to speak to the team. You are {}. {} {}\n",
        phase.scene(),
        session.occasion_line(),
        g.name,
        g.name,
        prompt::persona(world, career, g.who),
        voice::line(&voice::of(world, career, g.who)),
    );
    let tone = match g.tone {
        Shout::Encourage => "encouraging",
        Shout::Praise => "full of praise",
        Shout::DemandMore => "demanding more",
        Shout::FireUp => "fiery",
        Shout::CalmDown => "calming",
        Shout::Focus => "focused on the job",
        Shout::Rage => "demanding more",
    };
    system.push_str(&format!(
        "Write his speech: two to four short spoken sentences, {tone}, in his own voice, about this match and these team-mates. Then one or two players answer on new lines as 'Name: words'. Players who may answer:\n"
    ));
    let gid = match g.who {
        Who::Player(id) => Some(id),
        _ => None,
    };
    for id in speakers(world, career, &snap, side, phase, g.tone, &[]).into_iter().filter(|&i| Some(i) != gid).take(3) {
        system.push_str(&format!("- {} ({})\n", crate::talk::name(world, career, Who::Player(id)), temper_text(temper(world, career, id))));
    }
    system.push_str(&format!(
        "Start with '{}: ' for the speech. How it lands has already been decided: \"{}\" Match it. Any action must be a brief beat in [square brackets] only — never use *asterisks* or third-person narration. No lists. Never mention being an AI.",
        g.name, g.line
    ));
    let user = "Speak to the team.".to_string();
    let tokens = prompt::estimate(&system) + prompt::estimate(&user);
    Prompt { system: crate::talk::grounding::with_rule(system), history: Vec::new(), user, tokens, big: false }
}

/// The room's answer to someone else's speech when no AI is connected.
pub fn guest_reply(world: &World, career: &Career, session: &LiveSession, phase: Phase, g: &Guest) -> Vec<Said> {
    let mut out = vec![Said { speaker: Some(g.name.clone()), text: g.speech.clone() }];
    let snap = session.snapshot();
    let side = session.side();
    let gid = match g.who {
        Who::Player(id) => Some(id),
        _ => None,
    };
    let diff = i32::from(snap.score[side]) - i32::from(snap.score[1 - side]);
    let h = hash(&format!("{}|guest|{}", g.name, snap.frame));
    if let Some(id) = speakers(world, career, &snap, side, phase, g.tone, &[]).into_iter().find(|&i| Some(i) != gid) {
        let t = temper(world, career, id);
        let text = if g.power < 0.4 {
            pick(&["[half listening] Yeah.", "[shrugs] If you say so.", "[looks at the manager instead] Right."], h, 2).to_string()
        } else {
            room_line(phase, g.tone, t, diff, true, false, h, 2)
        };
        out.push(Said { speaker: Some(crate::talk::name(world, career, Who::Player(id))), text });
    }
    out
}

/// Names that may appear in a guest speech reply.
pub fn guest_names(world: &World, career: &Career, session: &LiveSession, g: &Guest) -> Vec<String> {
    let mut names = speaker_names(world, career, session, None);
    names.insert(0, g.name.clone());
    names
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tone_is_read_from_the_words() {
        assert_eq!(read_tone("That was not good enough, I expect more from you"), Shout::DemandMore);
        assert_eq!(read_tone("Well done lads, I'm proud of you"), Shout::Praise);
        assert_eq!(read_tone("Calm down and keep your heads"), Shout::CalmDown);
        assert_eq!(read_tone("I want more fight and intensity in the tackle"), Shout::FireUp);
        assert_eq!(read_tone("Stay focused and keep the shape"), Shout::Focus);
        assert_eq!(read_tone("Go out there"), Shout::Encourage);
        assert_eq!(read_tone("What the fuck was that shit?!"), Shout::Rage);
    }

    #[test]
    fn replies_are_split_by_speaker() {
        let names = vec!["Sam Okafor".to_string(), "Lee Park".to_string()];
        let r = parse_reply("Sam Okafor: We'll sort it, boss.\nPark: Yeah.\nSomeone else: hmm", &names);
        assert_eq!(r.len(), 3);
        assert_eq!(r[0].speaker.as_deref(), Some("Sam Okafor"));
        assert_eq!(r[1].speaker.as_deref(), Some("Lee Park"));
        assert_eq!(r[2].speaker, None);
    }

    #[test]
    fn praise_after_a_defeat_backfires() {
        assert!(after_match(Shout::Praise, -2, 6.5, false).0 < 0);
        assert!(after_match(Shout::Praise, 2, 6.5, false).0 > 0);
        assert!(after_match(Shout::DemandMore, 1, 7.0, true).0 < after_match(Shout::DemandMore, 1, 7.0, false).0);
    }

    #[test]
    fn asterisk_stage_directions_are_stripped_while_brackets_stay() {
        assert_eq!(
            strip_asterisk_actions("*looks down at his boots, then meets the manager's gaze* I won't drift. I'll find the gap."),
            "I won't drift. I'll find the gap."
        );
        assert_eq!(strip_asterisk_actions("[nods] Ready, boss."), "[nods] Ready, boss.");
        assert_eq!(strip_asterisk_actions("We *must* keep our shape. *claps twice*"), "We must keep our shape.");
        assert_eq!(strip_asterisk_actions("*sighs*"), "");
    }
}
