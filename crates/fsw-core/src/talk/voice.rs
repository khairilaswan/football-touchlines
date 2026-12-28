//! A fixed voice for every NPC, so two people never sound alike and the same
//! person sounds the same every time you talk to them.
//!
//! The voice is drawn from a hash of who they are (never from the career's
//! random stream, so it cannot change between talks) and leans on their
//! personality where they have one: an outgoing person gets a chatty habit,
//! a hot-headed one a short fuse. It adds about 60 tokens to a prompt.

use super::{name, Who};
use crate::career::Career;
use crate::model::{Personality, World};

/// How someone talks, for the prompt.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Voice {
    /// A verbal habit: "you often say 'to be fair'".
    pub habit: &'static str,
    /// Their sense of humour.
    pub humour: &'static str,
    /// Something in their life outside football they bring up now and then.
    pub interest: &'static str,
    /// What colours their outlook, from their strongest trait.
    pub outlook: Option<&'static str>,
}

/// Habits for chatty, outgoing people.
const CHATTY: &[&str] = &[
    "you go off on tangents and then catch yourself",
    "you tell little stories to make a point",
    "you call people 'pal' or 'mate'",
    "you laugh at your own jokes",
    "you love a dramatic pause before the punchline",
    "you finish thoughts with 'you know what I mean?'",
    "you use colourful comparisons ('like a cat on a hot tin roof')",
    "you get excited and talk in bursts",
];

/// Habits for quiet, reserved people.
const QUIET: &[&str] = &[
    "you speak in short, clipped sentences",
    "you choose words carefully and pause before answering",
    "you answer a question with a question when unsure",
    "you understate everything ('not ideal', 'could be worse')",
    "you are polite and a little formal",
    "you say 'hmm' or 'right' while thinking",
];

/// Habits anyone can have.
const ANY: &[&str] = &[
    "you prefer blunt football talk over fancy jargon",
    "you start important points with 'listen'",
    "when you have several points to make, you sometimes number them",
    "you quote an old coach you once worked under",
    "you use the odd word from your home language",
    "you are fond of old football sayings, half joking",
    "you get straight to the point",
    "you like to sum things up in one blunt line at the end",
    "you call the player 'boss' or 'gaffer'",
    "you think out loud",
];

const HUMOUR: &[&str] = &[
    "bone-dry and deadpan",
    "cheeky, you enjoy a wind-up",
    "self-deprecating",
    "you rarely joke; you are deadly serious about football",
    "warm and easy-going",
    "sarcastic when things go badly",
    "playful, you tease people you like",
    "dark gallows humour after a defeat",
];

const INTEREST: &[&str] = &[
    "you are a coffee snob",
    "you go fishing on days off",
    "you are learning the guitar, badly",
    "you are a new parent and short on sleep",
    "you love cooking and talk about food",
    "you follow horse racing",
    "you play chess online every night",
    "you are mad about cars",
    "you read history books",
    "you dote on your dog",
    "you play golf whenever you can",
    "you are doing an online course in the evenings",
    "you are doing up an old house",
    "you love live music and festivals",
    "you are obsessive about the gym",
    "you miss your hometown and family",
    "you are into video games",
    "you are always on some new diet",
    "you are a keen gardener",
    "you collect old football shirts",
];

/// What the strongest trait does to someone's outlook, for a high (true)
/// or low (false) score.
fn outlook(trait_name: &str, high: bool) -> Option<&'static str> {
    Some(match (trait_name, high) {
        ("ambition", true) => "you think big and talk about winning things",
        ("ambition", false) => "you are happy where you are and suspicious of hype",
        ("professionalism", true) => "you are obsessed with details and standards",
        ("professionalism", false) => "you take things easy and hate fuss",
        ("loyalty", true) => "you are proud of this club and its people",
        ("loyalty", false) => "you look after yourself first",
        ("temperament", false) => "you have a short fuse and say what you think",
        ("temperament", true) => "you stay calm and steady whatever happens",
        ("pressure", false) => "you worry and overthink",
        ("controversy", true) => "you love an argument and a strong opinion",
        ("extroversion", true) => "you are the life of the room",
        ("extroversion", false) => "you keep to yourself until you trust someone",
        ("empathy", true) => "you notice how others feel and ask about them",
        ("empathy", false) => "you have no time for feelings, only results",
        ("self_confidence", true) => "you are sure of yourself, bordering on cocky",
        ("self_confidence", false) => "you doubt yourself and look for reassurance",
        ("honesty", false) => "you bend the truth when it suits you",
        ("honesty", true) => "you are blunt and honest, even when it stings",
        ("patience", false) => "you want everything done yesterday",
        ("resilience", true) => "you shrug off setbacks",
        ("resilience", false) => "setbacks hit you hard",
        _ => return None,
    })
}

/// A stable 64-bit hash (FNV-1a) of the person, so the voice never changes.
fn hash(text: &str) -> u64 {
    text.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3))
}

fn pick<'a>(list: &[&'a str], h: u64, salt: u64) -> &'a str {
    let x = h.rotate_left((salt * 13) as u32) ^ salt.wrapping_mul(0x9e37_79b9_7f4a_7c15);
    list[(x % list.len() as u64) as usize]
}

fn personality(world: &World, who: Who) -> Option<&Personality> {
    match who {
        Who::Player(i) | Who::Guardian(i) => world.player(i).map(|x| &x.hidden.personality),
        Who::Staff(i) => world.staff.iter().find(|x| x.id == i).map(|x| &x.personality),
        Who::Owner(i) => world.owner(i).map(|x| &x.personality),
        Who::Agent(i) => world.agents.iter().find(|x| x.id == i).map(|x| &x.personality),
        Who::Journalist(i) => world.journalists.iter().find(|x| x.id == i).map(|x| &x.personality),
        Who::Referee(i) => world.referees.iter().find(|x| x.id == i).map(|x| &x.personality),
        Who::User => None,
    }
}

/// This person's voice. The same person always gets the same voice.
pub fn of(world: &World, career: &Career, who: Who) -> Voice {
    let h = hash(&format!("{}|{}", who.key(), name(world, career, who)));
    let p = personality(world, who);
    let get = |n: &str| p.and_then(|p| p.get(n)).map(i32::from);
    let habits = match get("extroversion") {
        Some(v) if v >= 62 => CHATTY,
        Some(v) if v <= 38 => QUIET,
        _ => ANY,
    };
    // Half the time take the habit from the full list, so outgoing people
    // still differ from each other.
    let habit = if h & 1 == 0 { pick(habits, h, 1) } else { pick(ANY, h, 1) };
    let outlook = p.and_then(|p| {
        let mut marked: Vec<(&str, i32)> = Personality::NAMES.iter().filter_map(|n| p.get(n).map(|v| (*n, i32::from(v)))).filter(|(_, v)| *v > 0).collect();
        // Strongest trait first; ties broken by the hash so similar people differ.
        marked.sort_by_key(|(n, v)| (std::cmp::Reverse((v - 50).abs()), hash(n) ^ h));
        marked.into_iter().filter(|(_, v)| (v - 50).abs() >= 18).find_map(|(n, v)| outlook(n, v >= 50))
    });
    Voice { habit, humour: pick(HUMOUR, h, 2), interest: pick(INTEREST, h, 3), outlook }
}

/// Quoted or lexical catchphrases associated with a verbal habit, so we can
/// programmatically suppress the habit from the prompt once used once in a chat.
pub fn habit_triggers(habit: &str) -> &'static [&'static str] {
    match habit {
        "you often say 'to be fair'" => &["to be fair"],
        "you start important points with 'listen'" => &["listen,", "listen."],
        "you finish thoughts with 'you know what I mean?'" => &["you know what i mean"],
        "you call people 'pal' or 'mate'" => &["pal", "mate"],
        "you understate everything ('not ideal', 'could be worse')" => &["not ideal", "could be worse"],
        "you say 'hmm' or 'right' while thinking" => &["hmm"],
        "you use colourful comparisons ('like a cat on a hot tin roof')" => &["hot tin roof"],
        _ => &[],
    }
}

/// True if the speaker has already used their verbal catchphrase in earlier turns of this chat.
pub fn habit_already_used(habit: &str, earlier_lines: &[&str]) -> bool {
    let triggers = habit_triggers(habit);
    if triggers.is_empty() {
        return false;
    }
    earlier_lines.iter().any(|line| {
        let low = line.to_lowercase();
        triggers.iter().any(|t| low.contains(t))
    })
}

/// One line for the persona card.
pub fn line(v: &Voice) -> String {
    line_for_conv(v, &[])
}

/// Conversation-aware voice line: omits the verbal catchphrase once the speaker
/// has already used it once in this conversation, preventing small local LLMs
/// from repeating "To be fair," every turn.
pub fn line_for_conv(v: &Voice, earlier_lines: &[&str]) -> String {
    let mut s = if habit_already_used(v.habit, earlier_lines) {
        format!(
            "Your voice: natural and varied (do NOT reuse your catchphrase again in this conversation). Humour: {}. Outside football, {}.",
            v.humour, v.interest
        )
    } else {
        format!(
            "Your voice: {} (show it at most once in this conversation, never in back-to-back replies). Humour: {}. Outside football, {}.",
            v.habit, v.humour, v.interest
        )
    };
    if let Some(o) = v.outlook {
        s.push_str(&format!(" At heart {o}."));
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hash_is_stable() {
        assert_eq!(hash("player:1|Sam Smith"), hash("player:1|Sam Smith"));
        assert_ne!(hash("player:1|Sam Smith"), hash("player:2|Sam Smith"));
    }
}
