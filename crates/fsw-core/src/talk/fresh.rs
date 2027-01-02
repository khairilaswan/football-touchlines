//! Keeping AI replies fresh: nobody says the same thing twice in one chat.
//!
//! Small local models copy. Given their earlier replies as their own chat
//! turns, or a speech habit like "you count points off: one, two", they
//! repeat the same words for every new question. Three guards, used by every
//! AI chat surface (NPC chats and meetings, press, team talks and shouts, the
//! bench, colour commentary, Kickfeed, the assistant):
//!
//! 1. [`transcript`]: earlier lines go into the prompt as a labelled record,
//!    never as the model's own turns, with a rule to say something new.
//! 2. [`is_repeat`] / [`new_part`]: a reply (or a sentence of it) whose words
//!    mostly match an earlier line is a repeat. Repeated sentences are
//!    dropped; a reply with nothing new is asked for again once
//!    ([`correction`]), then the game's own words are used.
//! 3. The voice habits in [`super::voice`] are flavour to use once in a
//!    while, not a template for every line.
//!
//! All of it is switched and tuned in Developer Studio (AI words > No
//! repeating).

crate::knobs! {
    KNOBS in "fresh", group "ai", section "No repeating";
    /// 1 = every AI reply is checked against what was already said in the same chat: repeated sentences are dropped and a reply with nothing new is asked for again, then the game's own words are used; 0 = off.
    pub GUARD_ON: u8 = 1 => [0, 1];
    /// How alike two lines must be to count as the same, as the share of their words that match (percent).
    pub OVERLAP: u8 = 70 => [40, 95];
    /// How many times the game asks the model again when its reply only repeats earlier lines (0 = never, use the game's words at once).
    pub RETRIES: u8 = 1 => [0, 3];
    /// How many earlier lines of a chat go into the prompt as the record of what was said.
    pub RECORD_LINES: u8 = 10 => [2, 20];
}

/// Whether the guard is on.
pub fn on() -> bool {
    GUARD_ON() != 0
}

fn words_of(s: &str) -> Vec<String> {
    s.to_lowercase()
        .split(|c: char| !c.is_alphanumeric() && c != '\'')
        .filter(|w| !w.is_empty())
        .map(|w| w.trim_matches('\'').to_string())
        .filter(|w| !w.is_empty())
        .collect()
}

/// Share of words two texts have in common (0 to 1), over the longer one.
fn overlap(a: &str, b: &str) -> f32 {
    let a = words_of(a);
    let b = words_of(b);
    if a.is_empty() || b.is_empty() {
        return 0.0;
    }
    let sa: std::collections::HashSet<&String> = a.iter().collect();
    let sb: std::collections::HashSet<&String> = b.iter().collect();
    sa.intersection(&sb).count() as f32 / sa.len().max(sb.len()) as f32
}

fn limit() -> f32 {
    f32::from(OVERLAP()) / 100.0
}

/// True when a line is the same as (or nearly) one said before: most of its
/// words match an earlier line. Always false with the guard off.
pub fn is_repeat(line: &str, earlier: &[String]) -> bool {
    on() && earlier.iter().any(|e| overlap(line, e) >= limit())
}

/// Splits a reply into sentences, keeping bracketed actions with the text
/// after them.
pub fn sentences(s: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let chars: Vec<char> = s.chars().collect();
    let mut depth = 0i32;
    for (i, &c) in chars.iter().enumerate() {
        cur.push(c);
        match c {
            '[' | '(' => depth += 1,
            ']' | ')' => depth = (depth - 1).max(0),
            _ => {}
        }
        let end = depth == 0 && matches!(c, '.' | '!' | '?') && chars.get(i + 1).is_none_or(|n| n.is_whitespace() || *n == '"');
        if end {
            out.push(cur.trim().to_string());
            cur.clear();
        }
    }
    if !cur.trim().is_empty() {
        out.push(cur.trim().to_string());
    }
    out.retain(|s| !s.is_empty());
    out
}

/// Sentences of the earlier lines, for sentence-by-sentence checks.
fn earlier_sentences(earlier: &[String]) -> Vec<String> {
    earlier.iter().flat_map(|e| sentences(e)).filter(|s| words_of(s).len() >= 3).collect()
}

/// The reply without the sentences that repeat an earlier line (or another
/// sentence of the same reply). Short sentences (under four words: "Yes,
/// boss.") are kept inside a fresh reply, while a whole reply that merely
/// repeats an earlier line (e.g. "Bold words." again) is dropped. The reply as
/// it was with the guard off.
pub fn new_part(reply: &str, earlier: &[String]) -> String {
    if !on() {
        return reply.trim().to_string();
    }
    if !earlier.is_empty() && is_repeat(reply, earlier) {
        return String::new();
    }
    let before = earlier_sentences(earlier);
    let mut kept: Vec<String> = Vec::new();
    for s in sentences(reply) {
        let long = words_of(&s).len() >= 4;
        if long && (before.iter().any(|b| overlap(&s, b) >= limit()) || kept.iter().any(|k| overlap(&s, k) >= limit())) {
            continue;
        }
        kept.push(s);
    }
    kept.join(" ").trim().to_string()
}

/// True when a reply says nothing new: it repeats an earlier line as a
/// whole, or little of it is left once its repeated sentences are dropped.
pub fn stale(reply: &str, earlier: &[String]) -> bool {
    if !on() || earlier.is_empty() || reply.trim().is_empty() {
        return false;
    }
    if is_repeat(reply, earlier) {
        return true;
    }
    let all = words_of(reply).len();
    let left = words_of(&new_part(reply, earlier)).len();
    all >= 6 && (left as f32) < 0.4 * all as f32
}

/// What to tell the model when its answer only repeated earlier lines.
pub fn correction() -> String {
    "Your last answer repeated what was already said earlier in this conversation. Answer again in the same form with new words: \
     react to the newest line only, add something not said before, and do not reuse earlier sentences, openings or verbal habits."
        .to_string()
}

/// The rule every chat prompt carries.
pub const RULE: &str = "Never repeat an earlier line, its opening words or its structure; each answer must add something new. \
     If nothing has changed since you last spoke, say so briefly in fresh words.";

/// Earlier lines of a chat as a labelled record for the system prompt, so
/// the model reads them as what was said, not as its own turns to copy.
/// `lines` are (speaker label, words), oldest first; only the last
/// [`RECORD_LINES`] go in. Empty when there is nothing yet.
pub fn transcript(title: &str, lines: &[(String, String)]) -> String {
    transcript_with_limit(title, lines, None)
}

/// Like [`transcript`], with an explicit upper limit on earlier lines
/// (e.g. from the player's `history_turns` setting; `Some(0)` omits the record).
pub fn transcript_with_limit(title: &str, lines: &[(String, String)], limit: Option<usize>) -> String {
    let n = limit.map(|l| l.min(usize::from(RECORD_LINES()))).unwrap_or_else(|| usize::from(RECORD_LINES()));
    if n == 0 {
        return String::new();
    }
    let recent: Vec<&(String, String)> = lines.iter().rev().take(n).rev().collect();
    if recent.is_empty() {
        return String::new();
    }
    let body: Vec<String> = recent.iter().map(|(who, t)| format!("- {who}: \"{}\"", t.trim())).collect();
    format!("\n{title}:\n{}\nThose lines have been said. {RULE}", body.join("\n"))
}

/// The other side's earlier lines of a chat history (entries marked as
/// theirs), without a "Name: " in front.
pub fn theirs(history: &[(bool, String)]) -> Vec<String> {
    history
        .iter()
        .filter(|(theirs, _)| *theirs)
        .map(|(_, t)| match t.split_once(": ") {
            Some((who, rest)) if who.split_whitespace().count() <= 4 && !who.contains('.') => rest.to_string(),
            _ => t.clone(),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn repeated_sentences_go() {
        let earlier =
            vec!["One, two, they're not creating much, but they're pressing high and disrupting our build-up. One, two, we need to switch play more."
                .to_string()];
        let again = "In the final third. They're not creating much, but they're pressing high and disrupting our build-up. Kayode's booking is a problem.";
        let fresh = new_part(again, &earlier);
        assert!(!fresh.contains("pressing high"), "{fresh}");
        assert!(fresh.contains("Kayode"), "{fresh}");
        assert!(is_repeat("They're not creating much but they're pressing high and disrupting our build-up, one, two, we need to switch play more.", &earlier));
        assert!(!is_repeat("Their left back keeps getting caught upfield; go at him.", &earlier));
        assert!(stale("They're not creating much, but they're pressing high and disrupting our build-up. Yes.", &earlier));
    }

    #[test]
    fn a_reply_does_not_repeat_itself() {
        let r = new_part("We need to press higher up the pitch. Honestly, we need to press higher up the pitch!", &[]);
        assert_eq!(sentences(&r).len(), 1, "{r}");
    }

    #[test]
    fn labels_come_off() {
        let h = vec![(false, "What do you see?".to_string()), (true, "Pickering: They press high.".to_string())];
        assert_eq!(theirs(&h), vec!["They press high.".to_string()]);
    }

    #[test]
    fn short_standalone_repeat_is_dropped_while_short_prefix_in_fresh_reply_stays() {
        let earlier = vec!["Bold words.".to_string(), "Yes, boss.".to_string()];
        assert_eq!(new_part("Bold words.", &earlier), "");
        assert_eq!(new_part("Yes, boss. I'll push harder in training.", &earlier), "Yes, boss. I'll push harder in training.");
    }
}
