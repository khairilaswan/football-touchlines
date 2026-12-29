//! Colour commentary: the rules write the play-by-play, and when the AI is on
//! the two voices in the gantry add a line or two of colour on the big
//! moments (goals, red cards, penalties, the whistles) and, on a rich setting,
//! now and then on the flow of the game.

use serde::{Deserialize, Serialize};

use super::live::LiveSession;
use super::teamtalk::{match_story_at, Said};
use super::Career;
use crate::model::World;
use crate::talk::prompt::{self, Prompt};

/// A moment the commentators react to, told by the play-by-play rules.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Moment {
    /// goal, red, penalty, woodwork, half_time, full_time, chance, flow, ...
    pub kind: String,
    /// "63'" as shown on the scoreboard.
    pub minute: String,
    /// What the play-by-play said.
    pub text: String,
    /// The last few lines of play-by-play, oldest first.
    #[serde(default)]
    pub recent: Vec<String>,
    /// Playback frame currently shown on screen (prevents spoiling pre-simulated future events).
    #[serde(default)]
    pub at_frame: Option<u32>,
}

/// The two voices in the gantry for this match: the play-by-play caller and
/// the summariser, an opinionated former player. Drawn from the world's
/// journalists so the same match always has the same pair.
pub fn commentators(world: &World, session: &LiveSession) -> (String, String) {
    let seed = session.stadium().bytes().fold(7u64, |h, b| h.wrapping_mul(31).wrapping_add(u64::from(b)));
    let names: Vec<String> = world.journalists.iter().map(|j| j.person.full_name()).collect();
    if names.len() >= 2 {
        let a = (seed % names.len() as u64) as usize;
        let mut b = ((seed / 7) % names.len() as u64) as usize;
        if b == a {
            b = (a + 1) % names.len();
        }
        (names[a].clone(), names[b].clone())
    } else {
        ("The commentator".into(), "The summariser".into())
    }
}

/// The prompt for a line or two of colour on `m`.
pub fn colour_prompt(world: &World, career: &Career, session: &LiveSession, m: &Moment) -> (Prompt, [String; 2]) {
    let snap = session.snapshot_at(m.at_frame);
    let [home, away] = session.sheets();
    let (lead, pundit) = commentators(world, session);
    let story = match_story_at(world, career, session, m.at_frame);
    let st = &snap.stats;
    let weather = format!("{:?}", session.weather()).to_lowercase();
    let mut system = format!(
        "You are the neutral TV commentary team for {} v {} at {} (weather: {weather}). {} Score {}-{}, {} minutes played. {story}\n\
         Shots {}-{}, on target {}-{}, possession {:.0}%-{:.0}%.\n\
         Voices:\n- {lead}: the play-by-play caller, vivid and quick, loves a turn of phrase.\n\
         - {pundit}: the summariser, a former pro, opinionated, explains why it happened and who is to blame or praise.\n",
        home.name,
        away.name,
        session.stadium(),
        session.occasion_line(),
        snap.score[0],
        snap.score[1],
        snap.minute,
        st[0].shots,
        st[1].shots,
        st[0].on_target,
        st[1].on_target,
        st[0].possession,
        st[1].possession,
    );
    let size = match m.kind.as_str() {
        "goal" | "red" | "full_time" => "two lines: the caller first, then the summariser",
        "flow" => "one line from the summariser about how the game is going",
        _ => "one or two lines",
    };
    system.push_str(&format!(
        "React to the moment below with {size}, each as 'Name: words', one or two spoken sentences each. Both voices are neutral TV broadcasters: always refer to both clubs and their players in the third person, never 'we', 'us' or 'our'. Be specific to these teams, names and the score; add colour the play-by-play did not: emotion, the crowd, what it means, a tactical point. Never invent goals, cards or events that are not given. No hashtags, no lists. Never mention being an AI."
    ));
    let used = session.colour_said();
    if !used.is_empty() {
        let last: Vec<String> = used.iter().rev().take(8).rev().map(|l| format!("- \"{l}\"")).collect();
        system.push_str(&format!("\nLines already used in this broadcast:\n{}\n{}", last.join("\n"), crate::talk::fresh::RULE));
    }
    let recent = if m.recent.is_empty() { String::new() } else { format!("Just before: {}\n", m.recent.join(" ")) };
    let user = format!("{recent}{} {}", m.minute, m.text);
    let tokens = prompt::estimate(&system) + prompt::estimate(&user);
    (Prompt { system: crate::talk::grounding::with_rule(system), history: Vec::new(), user, tokens, big: false }, [lead, pundit])
}

/// Splits the model's answer into lines by voice.
pub fn parse_colour(text: &str, names: &[String; 2]) -> Vec<Said> {
    let mut out = super::teamtalk::parse_reply(text, names);
    out.retain(|s| s.speaker.is_some());
    out.truncate(2);
    out
}

/// Drops colour lines that repeat one already used in this broadcast (or
/// their repeated sentences), and remembers the rest on the session.
pub fn keep_fresh(session: &mut LiveSession, lines: Vec<Said>) -> Vec<Said> {
    use crate::talk::fresh;
    let mut used: Vec<String> = session.colour_said().to_vec();
    let mut out = Vec::new();
    for mut s in lines {
        let t = fresh::new_part(&s.text, &used);
        if t.is_empty() || fresh::stale(&s.text, &used) {
            continue;
        }
        s.text = t;
        used.push(s.text.clone());
        out.push(s);
    }
    session.note_colour(out.iter().map(|s| s.text.clone()));
    out
}
