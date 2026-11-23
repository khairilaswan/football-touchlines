//! Keeping the assistant's prompt small enough for a local model.
//!
//! The assistant knows how every screen and feature works, and each new
//! feature adds a paragraph. Sent whole, that guide alone passed 8,000
//! tokens and local engines with an 8K window refused the request. Now the
//! prompt carries only the parts of the guide that match what the player
//! asked (and the last few lines of the chat), the menu's screen names with
//! descriptions only for the screens that match, and the whole prompt is
//! held under [`MAX_TOKENS`].

use std::collections::{BTreeMap, BTreeSet};

use super::Screen;
use crate::talk::prompt::estimate;

crate::knobs! {
    KNOBS in "assistant_prompt", group "ai", section "Assistant prompt size";
    /// Most tokens for the whole assistant prompt (rules, facts, how-tos and menu). Parts that matter least are left out to fit.
    pub MAX_TOKENS: u32 = 6000 => [1500, 16000];
    /// Most tokens of how-to notes (how screens and features work) picked for one question.
    pub GUIDE_TOKENS: u32 = 2500 => [0, 12000];
    /// Most tokens of menu descriptions; every screen name is always listed, descriptions only for the screens that match the question.
    pub MENU_TOKENS: u32 = 1200 => [0, 6000];
}

/// Common words that say nothing about the topic.
const STOP: &[&str] = &[
    "the", "and", "for", "you", "your", "are", "was", "were", "with", "that", "this", "what", "when", "where", "which", "who", "why", "how", "can", "could",
    "would", "should", "does", "did", "have", "has", "had", "from", "into", "about", "there", "their", "them", "they", "then", "than", "some", "any", "all",
    "our", "out", "not", "but", "his", "her", "him", "she", "its", "also", "just", "like", "want", "need", "please", "tell", "show", "know", "get", "got",
    "see", "find", "make", "made", "one", "two", "each", "every", "more", "most", "much", "many", "only", "own", "same", "other", "others", "here", "now",
    "too", "very", "will", "shall", "may", "might", "let", "lets", "use", "used", "being", "been", "game", "screen", "page", "player", "players", "club",
    "open", "thing", "things", "way", "work", "works", "hey", "hello", "thanks", "thank", "okay", "yes", "yeah",
];

/// Questions that name no topic word but point at one: words in the
/// question (any of the first list) add the topic words after them.
const HINTS: &[(&[&str], &str)] = &[
    (&["where", "find", "menu", "screen", "page"], "menu ctrl go to pin"),
    (&["why", "form", "playing", "mood", "happy", "unhappy", "morale", "confidence"], "performance dynamics states happiness"),
    (&["fans", "saying", "posts", "social", "online", "tweet"], "kickfeed"),
    (&["voice", "voices", "speak", "hear", "sound", "audio"], "voice sound"),
    (&["europe", "european", "continental"], "europe"),
    (&["late", "missed", "skip", "walk"], "missed meetings leaving early"),
];

/// `query` with the topic words its hints point at.
pub(super) fn with_hints(query: &str) -> String {
    let words: BTreeSet<String> = query.to_lowercase().split(|c: char| !c.is_alphanumeric()).map(String::from).collect();
    let mut out = query.to_string();
    for (when, add) in HINTS {
        if when.iter().any(|w| words.contains(*w)) {
            out.push(' ');
            out.push_str(add);
        }
    }
    out
}

/// Lower-case word stems of `text` (first five letters of words of three
/// letters or more), without common words.
fn stems(text: &str) -> BTreeSet<String> {
    text.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|w| w.len() >= 3 && !STOP.contains(w)).map(|w| w.chars().take(5).collect()).collect()
}

/// A heading at the start of a piece of the guide ("KICK-OFF TIMES: ...").
fn heading(s: &str) -> Option<&str> {
    let i = s.find(':')?;
    let h = &s[..i];
    let caps = h.chars().filter(|c| c.is_alphabetic()).count();
    (caps >= 4 && h.len() <= 60 && h.chars().all(|c| !c.is_lowercase())).then_some(h)
}

/// The guide cut into sentences, each with the heading it sits under.
fn pieces(sources: &[&str]) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for src in sources {
        let mut head = String::new();
        for para in src.split('\n') {
            let mut rest = para.trim();
            while !rest.is_empty() {
                // A sentence ends at ". " (or "; " in a very long run) before a capital or a quote.
                let b = rest.as_bytes();
                let mut end = rest.len();
                for i in 1..b.len().saturating_sub(1) {
                    if (b[i - 1] == b'.' || b[i - 1] == b'?') && b[i] == b' ' && (b[i + 1].is_ascii_uppercase() || b[i + 1] == b'"') {
                        end = i;
                        break;
                    }
                }
                let (s, r) = rest.split_at(end);
                let s = s.trim();
                if let Some(h) = heading(s) {
                    head = h.trim().to_string();
                }
                if !s.is_empty() {
                    out.push((head.clone(), s.to_string()));
                }
                rest = r.trim_start();
            }
        }
    }
    out
}

/// The sentences of `sources` that best match `query`, about `budget`
/// tokens at most, in their original order and grouped under their
/// headings. Empty when nothing matches.
pub(super) fn guide(sources: &[&str], query: &str, budget: u32) -> String {
    let want = stems(query);
    if want.is_empty() || budget == 0 {
        return String::new();
    }
    let all = pieces(sources);
    let piece_stems: Vec<(BTreeSet<String>, BTreeSet<String>)> = all.iter().map(|(h, s)| (stems(h), stems(s))).collect();
    // Rare words say more about the topic than common ones.
    let mut df: BTreeMap<&str, usize> = BTreeMap::new();
    for (h, s) in &piece_stems {
        for w in h.union(s) {
            *df.entry(w.as_str()).or_default() += 1;
        }
    }
    let n = all.len().max(1) as f64;
    let idf = |w: &str| (n / (1.0 + *df.get(w).unwrap_or(&0) as f64)).ln().max(0.1);
    let mut scored: Vec<(f64, usize)> = piece_stems
        .iter()
        .enumerate()
        .filter_map(|(i, (h, s))| {
            let score: f64 = want.iter().map(|w| if s.contains(w) { idf(w) } else { 0.0 } + if h.contains(w) { 0.5 * idf(w) } else { 0.0 }).sum();
            (score > 0.0).then_some((score, i))
        })
        .collect();
    scored.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
    let mut keep = BTreeSet::new();
    let mut used = 0;
    for (_, i) in scored {
        let t = estimate(&all[i].1) + 1;
        if used + t > budget {
            continue;
        }
        used += t;
        keep.insert(i);
    }
    // Group under headings, in the guide's order.
    let mut out = String::new();
    let mut last_head: Option<&str> = None;
    for i in keep {
        let (h, s) = &all[i];
        if last_head != Some(h.as_str()) {
            if !out.is_empty() {
                out.push('\n');
            }
            if !h.is_empty() && !s.starts_with(h.as_str()) {
                out.push_str(h);
                out.push_str(": ");
            }
            last_head = Some(h.as_str());
        } else {
            out.push(' ');
        }
        out.push_str(s);
    }
    out
}

/// The menu: every screen by name (the assistant opens screens by name),
/// with descriptions for the screens that best match `query`, about
/// `budget` tokens of them.
pub(super) fn menu(screens: &[Screen], query: &str, budget: u32) -> String {
    let want = stems(query);
    let name = |s: &Screen| if s.group.is_empty() { s.label.clone() } else { format!("{} > {}", s.group, s.label) };
    let mut ranked: Vec<(usize, usize)> = screens
        .iter()
        .enumerate()
        .filter(|(_, s)| !s.tip.is_empty())
        .map(|(i, s)| (stems(&format!("{} {} {}", s.group, s.label, s.tip)).intersection(&want).count(), i))
        .filter(|(n, _)| *n > 0)
        .collect();
    ranked.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    let mut tipped = BTreeSet::new();
    let mut used = 0;
    for (_, i) in ranked {
        let t = estimate(&screens[i].tip) + 2;
        if used + t <= budget {
            used += t;
            tipped.insert(i);
        }
    }
    // Screens with a description first (one a line), then the rest by name.
    let mut lines: Vec<String> = tipped.iter().map(|&i| format!("- {}: {}", name(&screens[i]), screens[i].tip.trim_end_matches('.'))).collect();
    lines.extend(screens.iter().enumerate().filter(|(i, _)| !tipped.contains(i)).map(|(_, s)| format!("- {}", name(s))));
    lines.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    const SRC: &str = "KICK-OFF TIMES: league matches are spread over the weekend. Until then the time shows TBC.\n\
        VOICE AND SOUND: Options > Voice and sound turns on a local voice engine. The match crowd reacts to goals.\n\
        EUROPE: three European club competitions. The draw is seeded by coefficient.";

    #[test]
    fn picks_what_was_asked_about() {
        let g = guide(&[SRC], "how do I turn on the voice?", 500);
        assert!(g.contains("VOICE AND SOUND"), "{g}");
        assert!(!g.contains("KICK-OFF"), "{g}");
        let g = guide(&[SRC], "when is the european draw", 500);
        assert!(g.contains("EUROPE: ") && g.contains("coefficient"), "{g}");
        assert!(guide(&[SRC], "hello", 500).is_empty());
    }

    #[test]
    fn stays_inside_the_budget() {
        let big = SRC.repeat(200);
        let g = guide(&[&big], "voice goals draw weekend", 300);
        assert!(estimate(&g) <= 340, "{}", estimate(&g));
    }

    #[test]
    fn menu_names_every_screen() {
        let s = vec![
            Screen { key: "a".into(), label: "Injuries".into(), tip: "Who is hurt and for how long".into(), group: "Squad".into() },
            Screen { key: "b".into(), label: "Finances".into(), tip: "Money in and out".into(), group: "Club".into() },
        ];
        let m = menu(&s, "where are the injuries", 100);
        assert!(m.contains("Squad > Injuries: Who is hurt"), "{m}");
        assert!(m.contains("- Club > Finances") && !m.contains("Money in"), "{m}");
    }
}
