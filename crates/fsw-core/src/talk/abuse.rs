//! Swearing and abuse in what the manager types, for the classic rules (AI
//! off, or a model that does not answer) and as a floor under the model.
//!
//! Words are matched as whole tokens or token prefixes, never as substrings
//! inside a longer word, so place names such as Scunthorpe or Penistone do
//! not set it off. Masked swearing (`f***`, `sh*t`, `sh1t`) still counts.

/// How bad it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Level {
    /// Swearing that is not aimed at anyone ("that was shit").
    Mild,
    /// Strong swearing or insults.
    Abusive,
    /// Threats, or strong swearing aimed at someone together with insults.
    Severe,
}

/// What was found and who it was aimed at.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Abuse {
    pub level: Level,
    /// Aimed at the referee or the officials.
    pub at_officials: bool,
    /// Aimed at the person spoken to ("you", "your").
    pub at_listener: bool,
}

impl Abuse {
    pub fn severe(&self) -> bool {
        self.level == Level::Severe
    }
    /// More than a stray swear word.
    pub fn serious(&self) -> bool {
        self.level >= Level::Abusive
    }
}

/// Strong swear words, matched as a token prefix ("fucking", "fucked").
const STRONG_PREFIX: &[&str] = &["fuck", "motherfuck", "cunt", "wank", "bastard", "twat", "bellend", "dickhead", "shithead", "arsehole", "asshole", "bullshit"];
/// Strong words matched only as whole tokens.
const STRONG_EXACT: &[&str] = &["prick", "pricks", "fk", "fck", "fkn", "fkin", "fking", "fcking", "stfu", "wtf", "ffs"];
/// Mild swearing, as a token prefix.
const MILD_PREFIX: &[&str] = &["shit", "bollock", "piss", "crap"];
/// Mild words matched only as whole tokens.
const MILD_EXACT: &[&str] = &["arse", "damn", "bloody", "sod"];
/// Insults at a person, whole tokens.
const INSULTS: &[&str] = &[
    "idiot", "idiots", "moron", "morons", "clown", "clowns", "disgrace", "scum", "muppet", "muppets", "loser", "losers", "imbecile", "cretin",
    "cheat", "cheats", "corrupt", "spineless", "gutless", "coward", "cowards",
];
/// Hard criticism: abuse only when it comes with swearing.
const HARSH: &[&str] = &["useless", "pathetic", "rubbish", "garbage", "joke", "blind", "disgraceful", "incompetent", "shambles"];
/// Threats: any of these token runs.
const THREATS: &[&[&str]] = &[
    &["kill", "you"],
    &["i'll", "kill"],
    &["ill", "kill"],
    &["break", "your"],
    &["smash", "your"],
    &["punch", "you"],
    &["deck", "you"],
    &["knock", "you", "out"],
    &["i'll", "have", "you"],
    &["watch", "your", "back"],
    &["see", "you", "outside"],
];
const OFFICIALS: &[&str] = &["ref", "refs", "referee", "referees", "linesman", "linesmen", "officials", "official", "var", "assistant", "fourth"];
const LISTENER: &[&str] = &["you", "your", "you're", "youre", "ya", "yer", "u", "ur", "yourself", "yourselves"];

/// Lowercased tokens, with common masking undone: digits and symbols used
/// as letters inside a word are read as letters, `*` stays as a mask.
fn tokens(text: &str) -> Vec<String> {
    let lower = text.to_lowercase();
    let mut out = Vec::new();
    for raw in lower.split(|c: char| c.is_whitespace() || matches!(c, ',' | '.' | '!' | '?' | ';' | ':' | '"' | '(' | ')' | '[' | ']' | '/')) {
        let t: String = raw
            .chars()
            .map(|c| match c {
                '1' | '!' | '|' => 'i',
                '0' => 'o',
                '3' => 'e',
                '4' | '@' => 'a',
                '$' | '5' => 's',
                '7' => 't',
                c => c,
            })
            .filter(|c| c.is_alphanumeric() || *c == '*' || *c == '\'')
            .collect();
        let t = t.trim_matches('\'').to_string();
        if !t.is_empty() {
            out.push(t);
        }
    }
    out
}

/// A masked word: `f***`, `f*ck`, `f**king`, `sh*t`, `s**t`, `c**t`.
fn masked(t: &str) -> Option<Level> {
    if !t.contains('*') || t.chars().all(|c| c == '*') {
        return None;
    }
    let first = t.chars().next()?;
    let len = t.chars().count();
    match first {
        'f' if len >= 3 => Some(Level::Abusive),
        'c' if len == 4 => Some(Level::Abusive),
        'b' if t.ends_with("ard") => Some(Level::Abusive),
        's' if (4..=6).contains(&len) => Some(Level::Mild),
        _ => None,
    }
}

/// Reads the words. `None` when there is no swearing or abuse in them.
pub fn read(text: &str) -> Option<Abuse> {
    let toks = tokens(text);
    if toks.is_empty() {
        return None;
    }
    let mut strong = 0;
    let mut mild = 0;
    let mut insults = 0;
    let mut harsh = 0;
    for t in &toks {
        if let Some(l) = masked(t) {
            if l == Level::Abusive {
                strong += 1;
            } else {
                mild += 1;
            }
            continue;
        }
        if STRONG_PREFIX.iter().any(|w| t.starts_with(w)) || STRONG_EXACT.contains(&t.as_str()) {
            strong += 1;
        } else if MILD_PREFIX.iter().any(|w| t.starts_with(w)) || MILD_EXACT.contains(&t.as_str()) {
            mild += 1;
        } else if INSULTS.contains(&t.as_str()) {
            insults += 1;
        } else if HARSH.contains(&t.as_str()) {
            harsh += 1;
        }
    }
    let threat = THREATS.iter().any(|run| toks.windows(run.len()).any(|w| w.iter().zip(run.iter()).all(|(a, b)| a == b)));
    let at_officials = toks.iter().any(|t| OFFICIALS.contains(&t.as_str()));
    let at_listener = toks.iter().any(|t| LISTENER.contains(&t.as_str()));
    // Hard criticism ("rubbish", "useless") is not abuse on its own; an
    // insult is, when aimed at someone, doubled up or sworn.
    let sworn = strong + mild > 0;
    let insulting = insults >= 2 || (insults >= 1 && (sworn || at_listener || at_officials)) || (sworn && harsh > 0 && (at_listener || at_officials));
    if !threat && strong == 0 && mild == 0 && !insulting {
        return None;
    }
    let level = if threat || (strong > 0 && insulting && (at_listener || at_officials)) || strong >= 3 {
        Level::Severe
    } else if strong > 0 || insulting {
        Level::Abusive
    } else {
        Level::Mild
    };
    Some(Abuse { level, at_officials, at_listener })
}

/// Shorthand: true for more than a stray swear word.
pub fn is_abusive(text: &str) -> bool {
    read(text).is_some_and(|a| a.serious())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_swearing_and_who_it_is_at() {
        let a = read("What the fuck was that shit?!").unwrap();
        assert_eq!(a.level, Level::Abusive);
        let r = read("The ref is fucking blind, a useless cheat").unwrap();
        assert!(r.at_officials);
        assert_eq!(r.level, Level::Severe);
        assert_eq!(read("That was shit").unwrap().level, Level::Mild);
        assert!(read("You're a f***ing disgrace").unwrap().serious());
        assert!(read("sh1t performance").is_some());
        assert!(read("I'll kill you").unwrap().severe());
    }

    #[test]
    fn leaves_clean_words_and_place_names_alone() {
        assert!(read("Well done lads, proud of you").is_none());
        assert!(read("We go to Scunthorpe on Saturday, then Penistone and Cockermouth").is_none());
        assert!(read("Not good enough, that was rubbish").is_none());
        assert!(read("You were rubbish today, not good enough").is_none());
        assert!(read("The class of the Essex side").is_none());
        assert!(read("Prickly conditions out there").is_none());
    }
}
