//! Full-time actions: what the manager does on the pitch at the final
//! whistle (see `fsw_core::career::whistle`). AI-led when AI is on.

use fsw_ai::{Mode, Request};
use fsw_core::career::teamtalk::Said;
use fsw_core::career::whistle::{self, Act, Offer};
use serde::Serialize;
use tauri::State;

use super::ai::{ask, grounded, AiState};
use super::{with_career, AppState};

#[derive(Serialize)]
pub struct WhistleReply {
    act: Act,
    /// What happened, as the AI (or the rules) wrote it.
    scene: Vec<Said>,
    /// How it landed, in words.
    landed: Vec<String>,
    ai_note: Option<String>,
    /// The actions again, with this one done.
    offers: Vec<Offer>,
}

/// The full-time actions switched on, and which are done.
#[tauri::command]
pub fn match_whistle_offers(state: State<'_, AppState>) -> Result<Vec<Offer>, String> {
    let live = state.live.lock().map_err(|e| e.to_string())?;
    let session = live.as_ref().ok_or("no match is being played")?;
    Ok(whistle::offers(session))
}

/// Does a full-time action, with what the manager says (may be empty).
#[tauri::command(async)]
pub async fn match_whistle(state: State<'_, AppState>, ai: State<'_, AiState>, act: Act, text: String) -> Result<WhistleReply, String> {
    let text: String = fsw_core::talk::mentions::plain(text.trim()).chars().take(400).collect();
    let led = ai.config().mode != Mode::Off && fsw_core::career::match_ai::ai_decides();
    let (req, names) = {
        let live = state.live.lock().map_err(|e| e.to_string())?;
        let session = live.as_ref().ok_or("no match is being played")?;
        whistle::check(session, act)?;
        with_career(&state, |w, c, _| {
            let p = whistle::prompt(w, c, session, act, &text);
            Ok((Request { system: p.system, history: p.history, user: p.user, big: false, json_mode: true }, whistle::speakers(w, c, session)))
        })?
    };
    let mut note = None;
    let mut led_answer = None;
    if led {
        let parse = |t: &str| whistle::parse(t, &names);
        match ask(&ai, &req).await {
            Ok(c) => match parse(&c.text) {
                Some(first) => {
                    let text_of = |r: &(Vec<Said>, Option<whistle::Verdict>)| {
                        let mut t = r.0.iter().map(|s| s.text.clone()).collect::<Vec<_>>().join(" ");
                        if let Some(v) = &r.1 {
                            t = format!("{t} {} {}", v.headline, v.fan_post);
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
                        }
                    }
                    if verdict.is_none() {
                        note = Some("The AI's verdict could not be read, so this changed nothing.".to_string());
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
    let (scene, landed) = with_career(&state, |w, c, _| {
        let (scene, verdict) = match led_answer {
            Some(a) => a,
            None => {
                let (s, v) = whistle::classic(w, c, session, act);
                (s, Some(v))
            }
        };
        let landed = whistle::record(w, c, session, act, &text, scene.clone(), verdict.as_ref())?;
        Ok((scene, landed))
    })?;
    Ok(WhistleReply { act, scene, landed, ai_note: note, offers: whistle::offers(session) })
}
