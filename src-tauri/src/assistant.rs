//! The pinned assistant. The rules live in `fsw_core::career::assistant`.
//! With AI off they read every request. With AI on, every message goes to
//! the model first so the player can chat; the model reads the whole
//! request (no keyword matching first), sees only what the club knows, and
//! any command it gives runs through the same rules. Names from outside the
//! game world are caught (see `fsw_core::talk::grounding`), and numbers the
//! game did not give it are dropped. Anything that changes the career waits
//! for the player's yes (`assistant_do`). In light mode simple asks are
//! answered by the rules (menu search) without the model.

use fsw_ai::{Mode, Request};
use fsw_core::career::assistant::{self, doing, Reply, Screen};
use serde::Serialize;
use tauri::State;

use crate::ai::{ask, grounded, weak_pc, AiState};
use crate::{with_career, with_career_read, AppState};

#[derive(Serialize)]
pub(crate) struct AssistantReply {
    #[serde(flatten)]
    reply: Reply,
    /// "classic" (the game's own rules) or "ai".
    voice: &'static str,
    /// Why the classic reply was used when AI is on.
    ai_note: Option<String>,
}

/// Most earlier lines sent to the model.
const HISTORY: usize = 8;

/// Whether light mode is on for this PC.
fn light(ai: &AiState, prefs: &doing::Prefs) -> bool {
    match prefs.light {
        doing::Light::On => true,
        doing::Light::Off => false,
        doing::Light::Auto => weak_pc(ai),
    }
}

#[tauri::command(async)]
pub(crate) async fn assistant_say(
    state: State<'_, AppState>,
    ai: State<'_, AiState>,
    text: String,
    screens: Vec<Screen>,
    history: Option<Vec<(bool, String)>>,
) -> Result<AssistantReply, String> {
    let classic = |note: Option<String>| -> Result<AssistantReply, String> {
        let reply = with_career(&state, |w, c, _| Ok(assistant::handle(w, c, &text, &screens)))?;
        Ok(AssistantReply { reply, voice: "classic", ai_note: note })
    };
    if ai.config().mode == Mode::Off {
        return classic(None);
    }
    // Light mode: the rules answer simple asks at once.
    let prefs = with_career_read(&state, "assistant_say_prefs", |_, c, _| Ok(c.assistant.clone()))?;
    if light(&ai, &prefs) {
        if let Some(reply) = with_career(&state, |w, c, _| Ok(doing::quick(w, c, &text, &screens)))? {
            return Ok(AssistantReply { reply, voice: "classic", ai_note: None });
        }
    }
    let eff = ai.effective();
    let budget = fsw_ai::gateway::prompt_budget(&eff, 4096);
    let history_turns = eff.advanced.history_turns;
    let mut history = history.unwrap_or_default();
    // The player's last lines help pick which how-tos go in (follow-ups).
    let recent: Vec<String> = history.iter().filter(|(mine, _)| *mine).map(|(_, t)| t.clone()).collect();
    let (mut system, user) = with_career_read(&state, "assistant_chat_prompt", |w, c, _| Ok(assistant::chat_prompt_with_budget(w, c, &text, &screens, &recent, Some(budget))))?;
    let max_hist = history_turns.map(|n| (n as usize).min(HISTORY)).unwrap_or(HISTORY);
    let skip = history.len().saturating_sub(max_hist);
    history.drain(..skip);
    let history: Vec<(bool, String)> = history.into_iter().map(|(mine, t)| (mine, t.chars().take(400).collect())).collect();
    // What the model may quote numbers from: its facts, the request and the chat so far.
    let known = format!("{system}\n{user}\n{}", history.iter().map(|h| h.1.as_str()).collect::<Vec<_>>().join("\n"));
    // The chat so far goes in as a record, not as the model's own turns, so
    // it does not copy its earlier answers; what it said is checked after.
    let earlier: Vec<String> = history.iter().filter(|(mine, _)| !*mine).map(|(_, t)| t.clone()).collect();
    let lines: Vec<(String, String)> = history.iter().map(|(mine, t)| (if *mine { "Manager" } else { "You" }.to_string(), t.clone())).collect();
    system.push_str(&fsw_core::talk::fresh::transcript_with_limit("Earlier in this chat", &lines, history_turns.map(|n| n as usize)));
    let req = Request { system, history: Vec::new(), user, big: false, json_mode: true };
    let answer = match ask(&ai, &req).await {
        Ok(c) => match assistant::parse_chat(&c.text) {
            Some(a) => {
                // Keep the assistant inside the game world too.
                let (mut a, bad) = grounded(&state, &ai, &req, a, |a: &assistant::ChatAnswer| a.reply.clone(), assistant::parse_chat, &earlier).await;
                if !bad.is_empty() {
                    a.reply = fsw_core::talk::grounding::strip(&a.reply, &bad);
                    if a.reply.is_empty() && a.command.is_none() {
                        return classic(Some("The AI mentioned people outside this game world, so the classic reply was used.".into()));
                    }
                }
                // Stats only from the game: sentences with made-up numbers go.
                let checked = fsw_core::career::match_ai::only_real_numbers(&a.reply, &known);
                if checked.is_empty() && !a.reply.is_empty() && a.command.is_none() {
                    return classic(Some("The AI quoted numbers the game doesn't have, so the classic reply was used.".into()));
                }
                a.reply = checked;
                a
            }
            None => return classic(Some("The AI's answer could not be read, so the classic reply was used.".into())),
        },
        Err(e) => return classic(Some(format!("Classic reply used: {e}."))),
    };
    let reply = with_career(&state, |w, c, _| Ok(assistant::apply_chat(w, c, &text, &screens, answer)))?;
    Ok(AssistantReply { reply, voice: "ai", ai_note: None })
}

/// The player said yes: the game does the job.
#[tauri::command(async)]
pub(crate) fn assistant_do(state: State<AppState>, job: doing::Job, screens: Vec<Screen>) -> Result<Reply, String> {
    with_career(&state, |w, c, _| Ok(doing::perform(w, c, job, &screens)))
}

/// The morning briefing: the game's facts, in the persona's voice and the
/// chosen language when the AI is on.
#[tauri::command(async)]
pub(crate) async fn assistant_briefing(state: State<'_, AppState>, ai: State<'_, AiState>) -> Result<Reply, String> {
    let (mut reply, facts, prefs) =
        with_career_read(&state, "assistant_briefing", |w, c, _| Ok((assistant::briefing(w, c), doing::briefing_facts(w, c), c.assistant.clone())))?;
    if ai.config().mode == Mode::Off || light(&ai, &prefs) || facts.is_empty() {
        return Ok(reply);
    }
    let (system, user) = with_career_read(&state, "assistant_briefing_prompt", |w, c, _| Ok(doing::briefing_prompt(w, c, &facts)))?;
    let known = facts.join(" ");
    let req = Request { system, history: Vec::new(), user, big: false, json_mode: true };
    if let Ok(c) = ask(&ai, &req).await {
        if let Some(a) = assistant::parse_chat(&c.text) {
            let ok = with_career_read(&state, "assistant_briefing_verify", |w, c, _| Ok(fsw_core::talk::grounding::verify(w, c, &known, &a.reply).is_ok()))?;
            let text = fsw_core::career::match_ai::only_real_numbers(&a.reply, &known);
            if ok && !text.is_empty() {
                reply.text = text;
            }
        }
    }
    Ok(reply)
}

#[derive(Serialize)]
pub(crate) struct AssistantPrefs {
    #[serde(flatten)]
    prefs: doing::Prefs,
    /// Whether light mode is on right now (Auto follows the PC).
    light_now: bool,
}

#[tauri::command(async)]
pub(crate) fn assistant_prefs(state: State<AppState>, ai: State<AiState>) -> Result<AssistantPrefs, String> {
    let prefs = with_career_read(&state, "assistant_prefs", |_, c, _| Ok(c.assistant.clone()))?;
    Ok(AssistantPrefs { light_now: light(&ai, &prefs), prefs })
}

#[tauri::command(async)]
pub(crate) fn assistant_set_prefs(state: State<AppState>, ai: State<AiState>, prefs: doing::Prefs) -> Result<AssistantPrefs, String> {
    let prefs = with_career(&state, |_, c, _| {
        doing::set_prefs(c, prefs);
        Ok(c.assistant.clone())
    })?;
    Ok(AssistantPrefs { light_now: light(&ai, &prefs), prefs })
}

#[tauri::command(async)]
pub(crate) fn assistant_log(state: State<AppState>) -> Result<Vec<doing::SavedChatLine>, String> {
    with_career_read(&state, "assistant_log", |_, c, _| Ok(c.assistant.chat_log.clone()))
}

#[tauri::command(async)]
pub(crate) fn assistant_set_log(state: State<AppState>, lines: Vec<doing::SavedChatLine>) -> Result<(), String> {
    with_career(&state, |_, c, _| {
        doing::set_chat_log(c, lines);
        Ok(())
    })
}
