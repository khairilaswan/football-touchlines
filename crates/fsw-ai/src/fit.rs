//! Keeping a request inside the model's context window.
//!
//! Every prompt builder has its own budget, but a local server can be
//! started with a small context (4096 or 8192 tokens) and a long chat or a
//! big save can still push a prompt past it. The server then refuses the
//! whole request ("exceeds the available context size") and the game falls
//! back to its classic words. [`fit`] shortens a request instead: oldest
//! chat lines first, then lines from the middle of the instructions (the
//! start says who is speaking and the end says how to answer, so both stay).

use crate::gateway::Request;

/// A conservative token estimate (same rule as the prompt builders): the
/// larger of about 3.6 characters a token and 1.33 tokens a word.
pub fn estimate(text: &str) -> u32 {
    let chars = text.chars().count() as f64;
    let words = text.split_whitespace().count() as f64;
    (chars / 3.6).max(words * 1.33).ceil() as u32
}

/// Estimated tokens for a whole request, with a little for the chat format.
pub fn tokens(req: &Request) -> u32 {
    estimate(&req.system) + req.history.iter().map(|(_, t)| estimate(t) + 4).sum::<u32>() + estimate(&req.user) + 16
}

/// The context size named in a server's "too long" refusal, if `error` is
/// one (llama.cpp: "request (8315 tokens) exceeds the available context size
/// (8192 tokens)"; also OpenAI-style "maximum context length is 8192").
pub fn overflow_limit(error: &str) -> Option<u32> {
    let e = error.to_ascii_lowercase();
    let at = ["available context size", "maximum context length", "context length", "context window", "n_ctx"]
        .iter()
        .find_map(|k| e.find(k).map(|i| i + k.len()))?;
    let digits: String = e[at..].chars().skip_while(|c| !c.is_ascii_digit()).take_while(|c| c.is_ascii_digit()).collect();
    digits.parse().ok().filter(|n: &u32| *n >= 256)
}

/// Whether `error` says the prompt was too long for the model.
pub fn is_overflow(error: &str) -> bool {
    let e = error.to_ascii_lowercase();
    overflow_limit(error).is_some() || e.contains("exceeds the available context") || e.contains("context_length_exceeded") || e.contains("prompt is too long")
}

/// `req` shortened to about `budget` estimated tokens. Unchanged when it fits.
pub fn fit(req: &Request, budget: u32) -> Request {
    let mut out = req.clone();
    let budget = budget.max(200);
    // The player's own line is kept, but not a wall of text.
    if estimate(&out.user) > budget / 4 {
        out.user = out.user.chars().take((budget as usize / 4) * 3).collect();
    }
    // Oldest chat lines go first, down to the last two.
    while tokens(&out) > budget && out.history.len() > 2 {
        out.history.remove(0);
    }
    if tokens(&out) > budget {
        out.system = squeeze(&out.system, budget.saturating_sub(tokens(&Request { system: String::new(), ..out.clone() })));
    }
    while tokens(&out) > budget && !out.history.is_empty() {
        out.history.remove(0);
    }
    out
}

/// Drops whole lines from the middle of `text` (then shortens the longest
/// line left) until it is about `budget` tokens. The first and last lines
/// are kept: the persona and the answer format.
fn squeeze(text: &str, budget: u32) -> String {
    let mut lines: Vec<&str> = text.lines().collect();
    let joined = |l: &[&str]| l.join("\n");
    while estimate(&joined(&lines)) > budget && lines.len() > 3 {
        // Lose the line just past the middle, so the start keeps a little more.
        let i = lines.len() / 2;
        lines.remove(i);
    }
    let mut s = joined(&lines);
    if estimate(&s) > budget {
        // A few huge lines: keep the start and the end of the text.
        let chars: Vec<char> = s.chars().collect();
        let keep = ((budget as f64) * 3.4) as usize;
        if keep < chars.len() {
            let head = keep * 2 / 3;
            let tail = keep - head;
            s = format!("{}\n…\n{}", chars[..head].iter().collect::<String>(), chars[chars.len() - tail..].iter().collect::<String>());
        }
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    fn req(lines: usize, history: usize) -> Request {
        let system = (0..lines).map(|i| format!("Line {i}: some words about the club and the season to pad it out a little.")).collect::<Vec<_>>().join("\n");
        Request {
            system: format!("You are Sam, the physio.\n{system}\nAnswer with JSON only."),
            history: (0..history).map(|i| (i % 2 == 0, format!("Earlier line number {i} of the chat, said a while ago."))).collect(),
            user: "How is the knee?".into(),
            big: false,
        }
    }

    #[test]
    fn reads_the_limit_from_the_refusal() {
        let e = "400 Bad Request: request (8315 tokens) exceeds the available context size (8192 tokens), try increasing it";
        assert_eq!(overflow_limit(e), Some(8192));
        assert!(is_overflow(e));
        assert_eq!(overflow_limit("This model's maximum context length is 4096 tokens"), Some(4096));
        assert!(!is_overflow("401 Unauthorized"));
    }

    #[test]
    fn fits_and_keeps_both_ends() {
        let r = req(600, 20);
        assert!(tokens(&r) > 6000);
        let f = fit(&r, 2000);
        assert!(tokens(&f) <= 2000, "{}", tokens(&f));
        assert!(f.system.starts_with("You are Sam"));
        assert!(f.system.ends_with("Answer with JSON only."));
        assert_eq!(f.user, r.user);
        // Newest chat lines are the ones kept.
        if let Some(last) = f.history.last() {
            assert_eq!(last, r.history.last().unwrap());
        }
    }

    #[test]
    fn small_requests_are_untouched() {
        let r = req(5, 3);
        assert_eq!(fit(&r, 4000), r);
    }

    #[test]
    fn one_huge_line_is_cut_in_the_middle() {
        let r = Request { system: format!("Start. {} End.", "word ".repeat(20000)), history: vec![], user: "hi".into(), big: false };
        let f = fit(&r, 1000);
        assert!(tokens(&f) <= 1100, "{}", tokens(&f));
        assert!(f.system.starts_with("Start."));
        assert!(f.system.ends_with("End."));
    }
}
