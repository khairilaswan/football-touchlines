//! Keep the match unlocked throughout inference. A missing, invalid or
//! late completion leaves the game in charge of the spoken fallback.
use super::{request_text, voice, with_career, AiState, AppState, Mode, Request, Serialize, State};
use fsw_core::career::{confront, sideline};

#[tauri::command]
pub fn match_people(state: State<AppState>) -> Result<sideline::Panel, String> {
    let live = state.live.lock().map_err(|e| e.to_string())?;
    let session = live.as_ref().ok_or("No live match.")?;
    with_career(&state, |w, c, _| Ok(sideline::panel(w, c, session)))
}

#[derive(Serialize)]
pub struct WordReply {
    exchange: sideline::Exchange,
    snapshot: fsw_core::matchsim::engine::LiveSnapshot,
    view: confront::View,
    voice: String,
}

#[tauri::command(async)]
pub async fn match_word(
    state: State<'_, AppState>,
    ai: State<'_, AiState>,
    listener: sideline::Listener,
    text: String,
    at_frame: Option<u32>,
) -> Result<WordReply, String> {
    let draft = {
        let live = state.live.lock().map_err(|e| e.to_string())?;
        let session = live.as_ref().ok_or("No live match.")?;
        with_career(&state, |w, c, _| sideline::prepare_at(w, c, session, listener, &text, at_frame))?
    };
    let cfg = ai.config();
    let reply = if cfg.mode == Mode::Off {
        None
    } else {
        let req = Request { system: draft.system.clone(), history: draft.history.clone(), user: draft.user.clone(), big: false, json_mode: true };
        let schema = draft.schema();
        tokio::time::timeout(std::time::Duration::from_secs(8), request_text(&ai, &req, Some(&schema))).await.ok().and_then(Result::ok).map(|r| r.text)
    };
    let mut live = state.live.lock().map_err(|e| e.to_string())?;
    let session = live.as_mut().ok_or("The match has ended.")?;
    with_career(&state, |w, c, _| {
        let exchange = sideline::resolve(w, c, session, draft, reply.as_deref())?;
        let used_voice = if exchange.source == "model" { voice(&cfg) } else { "classic".to_string() };
        Ok(WordReply { exchange, snapshot: session.snapshot(), view: confront::view(w, c, session), voice: used_voice })
    })
}
