//! Reading raw text from a language model: dropping its visible reasoning
//! and finding the JSON object in what is left.
//!
//! Reasoning models (Qwen3, DeepSeek-R1, QwQ) served by Ollama, LM Studio or
//! another OpenAI-compatible server can put their thinking in the answer,
//! between `<think>` tags. When the reply runs out of tokens mid-thought the
//! closing tag never comes, and some chat templates open the block in the
//! prompt so only the closing tag appears. Neither may reach the player.

use serde::de::DeserializeOwned;

const OPEN: &[&str] = &["<think>", "<thinking>"];
const CLOSE: &[&str] = &["</think>", "</thinking>"];

/// Earliest of `tags` in `lower` at or after `from`: (start, end).
fn first_tag(lower: &str, from: usize, tags: &[&str]) -> Option<(usize, usize)> {
    tags.iter().filter_map(|t| lower[from..].find(t).map(|i| (from + i, from + i + t.len()))).min()
}

/// `raw` without the model's thinking. Closed `<think>` blocks go (any
/// case, `<thinking>` too); a block that is never closed takes the rest of
/// the text with it; a closing tag with no opening tag before it ends a
/// block that the prompt opened, so everything up to it goes.
pub fn strip_thinking(raw: &str) -> String {
    // ASCII lowering keeps every byte offset the same as in `raw`.
    let lower = raw.to_ascii_lowercase();
    let mut out = String::with_capacity(raw.len());
    let mut at = 0;
    if let Some((_, close_end)) = first_tag(&lower, 0, CLOSE) {
        if first_tag(&lower, 0, OPEN).is_none_or(|(open, _)| open > close_end) {
            at = close_end;
        }
    }
    while at < raw.len() {
        match first_tag(&lower, at, OPEN) {
            Some((open, open_end)) => {
                out.push_str(&raw[at..open]);
                match first_tag(&lower, open_end, CLOSE) {
                    Some((_, close_end)) => at = close_end,
                    None => return out,
                }
            }
            None => {
                out.push_str(&raw[at..]);
                break;
            }
        }
    }
    out
}

/// The first JSON object in `s` that reads as a `T` and passes `ok`. Tries
/// the span from the first `{` to the last `}` first (a clean answer), then
/// each `{` in turn, so a stray brace in a preamble ("Sure {here}: ...") or
/// text after the object does not hide it.
pub fn find_json<T: DeserializeOwned>(s: &str, ok: impl Fn(&T) -> bool) -> Option<T> {
    if let (Some(a), Some(b)) = (s.find('{'), s.rfind('}')) {
        if b > a {
            if let Ok(t) = serde_json::from_str::<T>(&s[a..=b]) {
                if ok(&t) {
                    return Some(t);
                }
            }
        }
    }
    for (i, _) in s.match_indices('{') {
        let mut it = serde_json::Deserializer::from_str(&s[i..]).into_iter::<T>();
        if let Some(Ok(t)) = it.next() {
            if ok(&t) {
                return Some(t);
            }
        }
    }
    None
}

/// Whether text that did not read as JSON still looks like a JSON answer
/// (broken or cut off), so it must not be shown as plain speech.
pub fn looks_like_json_answer(s: &str) -> bool {
    s.trim_start().starts_with('{') || s.contains("\"reply\"") || s.contains("```")
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    #[test]
    fn thinking_goes_closed_unclosed_and_promptopened() {
        assert_eq!(strip_thinking("<think>hm</think>{\"a\":1}"), "{\"a\":1}");
        assert_eq!(strip_thinking("A <THINK>x</THINK>B<thinking>y</thinking>C"), "A BC");
        assert_eq!(strip_thinking("<think>The manager is asking about tactics, I should"), "");
        assert_eq!(strip_thinking("Hi. <think>cut off"), "Hi. ");
        assert_eq!(strip_thinking("reasoning from the prompt\n</think>\nAnswer"), "\nAnswer");
        assert_eq!(strip_thinking("Plain answer."), "Plain answer.");
    }

    #[test]
    fn json_is_found_past_stray_braces_and_trailing_text() {
        let s = "Sure {here}: ```json\n{\"reply\": \"Yes\", \"changes\": {\"morale\": 2}}\n```";
        let v: Value = find_json(s, |v: &Value| v.get("reply").is_some()).unwrap();
        assert_eq!(v["reply"], "Yes");
        let v: Value = find_json("{\"reply\": \"A\"} and {\"x\": 1}", |v: &Value| v.get("reply").is_some()).unwrap();
        assert_eq!(v["reply"], "A");
        assert!(find_json::<Value>("{\"reply\": \"broken\", \"m\": +2,}", |_| true).is_none());
    }
}
