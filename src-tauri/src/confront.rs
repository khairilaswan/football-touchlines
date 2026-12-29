//! Touchline confrontations during play: the manager turns to the
//! officials, the other bench, the fans or the ball boys (see
//! `fsw_core::career::confront`). AI-led when AI is on; the game rolls any
//! card itself.

use fsw_ai::{Mode, Request};
use fsw_core::career::confront::{self, Clash, Target, View};
use fsw_core::career::teamtalk::Said;
use fsw_core::matchsim::engine::LiveSnapshot;
use serde::Serialize;
use tauri::State;

use super::ai::{ask, grounded, AiState};
use super::{with_career, AppState};

#[derive(Serialize)]
pub struct ConfrontReply {
    clash: Clash,
    /// How it landed, in words.
    landed: Vec<String>,
    ai_note: Option<String>,
    /// The panel again, after this.
    view: View,
    snapshot: LiveSnapshot,
}

/// Who the manager can turn to now, and his record in this match.
#[tauri::command]
pub fn match_confront_view(state: State<'_, AppState>) -> Result<View, String> {
    let live = state.live.lock().map_err(|e| e.to_string())?;
    let session = live.as_ref().ok_or("no match is being played")?;
    with_career(&state, |w, c, _| Ok(confront::view(w, c, session)))
}

/// Turns to someone on the touchline, with an approach and (maybe) words.
#[tauri::command(async)]
pub async fn match_confront(
    state: State<'_, AppState>,
    ai: State<'_, AiState>,
    target: Target,
    approach: String,
    text: String,
) -> Result<ConfrontReply, String> {
    let text: String = fsw_core::talk::mentions::plain(text.trim()).chars().take(300).collect();
    if approach == "say" && text.trim().is_empty() {
        return Err("say something first".into());
    }
    let led = ai.config().mode != Mode::Off && fsw_core::career::match_ai::ai_decides();
    let (req, names) = {
        let live = state.live.lock().map_err(|e| e.to_string())?;
        let session = live.as_ref().ok_or("no match is being played")?;
        confront::check(session, Some(target))?;
        with_career(&state, |w, c, _| {
            let p = confront::prompt(w, c, session, target, &approach, &text)?;
            Ok((Request { system: p.system, history: p.history, user: p.user, big: false, json_mode: true }, confront::speakers(w, c, session)))
        })?
    };
    let mut note = None;
    let mut led_answer = None;
    if led {
        let parse = |t: &str| confront::parse(t, &names);
        match ask(&ai, &req).await {
            Ok(c) => match parse(&c.text) {
                Some(first) => {
                    let text_of = |r: &(Vec<Said>, Option<confront::Verdict>)| {
                        let mut t = r.0.iter().map(|s| s.text.clone()).collect::<Vec<_>>().join(" ");
                        if let Some(v) = &r.1 {
                            t = format!("{t} {} {} {}", v.headline, v.fan_post, v.their_post);
                        }
                        t
                    };
                    let ((mut scene, mut verdict), bad) = grounded(&state, &ai, &req, first, text_of, parse, &[]).await;
                    if !bad.is_empty() {
                        use fsw_core::talk::grounding::strip;
                        for s in &mut scene {
                            s.text = strip(&s.text, &bad);
                        }
                        scene.retain(|s| !s.text.is_empty());
                        if let Some(v) = &mut verdict {
                            v.headline = strip(&v.headline, &bad);
                            v.fan_post = strip(&v.fan_post, &bad);
                            v.their_post = strip(&v.their_post, &bad);
                        }
                    }
                    if verdict.is_none() {
                        note = Some("The AI's verdict could not be read, so only the officials' response counts.".to_string());
                    }
                    if !scene.is_empty() {
                        led_answer = Some((scene, verdict));
                    }
                }
                None => note = Some("The AI's answer could not be read, so the classic rules decided.".to_string()),
            },
            Err(e) => note = Some(format!("Classic rules used: {e}.")),
        }
    }
    let mut live = state.live.lock().map_err(|e| e.to_string())?;
    let session = live.as_mut().ok_or("no match is being played")?;
    let (out, view) = with_career(&state, |w, c, _| {
        let (scene, verdict) = match led_answer {
            Some(a) => a,
            None => {
                let (s, v) = confront::classic(w, c, session, target, &approach, &text)?;
                (s, Some(v))
            }
        };
        let out = confront::record(w, c, session, target, &approach, &text, scene, verdict.as_ref())?;
        Ok((out, confront::view(w, c, session)))
    })?;
    Ok(ConfrontReply { clash: out.clash, landed: out.landed, ai_note: note, view, snapshot: session.snapshot() })
}
