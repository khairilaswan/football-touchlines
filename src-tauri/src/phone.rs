//! Tauri commands for the unified manager's Phone (Contacts, multi-hop contact
//! discovery, KickChat DMs & groups, group invites, and Calls).
//! All game rules live in `fsw_core::talk::phone`; when AI is configured,
//! KickChat replies can be naturally phrased while preserving deterministic state.

use fsw_ai::Request;
use fsw_core::model::Id;
use fsw_core::talk::comms::Subject;
use fsw_core::talk::phone::{
    self, AskContactResult, CallAttemptResult, CallRecord, ContactEntry, CreateGroupResult, MsgStatus, PhoneView, SendKickChatResult, ThreadKind, ThreadView,
    WorldTarget,
};
use fsw_core::talk::{self, Who};
use serde::Serialize;
use tauri::State;

use super::ai::{self, AiState};
use super::{with_career, AppState};

#[tauri::command(async)]
pub fn phone_view(state: State<AppState>) -> Result<PhoneView, String> {
    with_career(&state, |w, c, _| Ok(phone::view(w, c)))
}

#[tauri::command(async)]
pub fn phone_open_dm(state: State<AppState>, who: Who) -> Result<ThreadView, String> {
    with_career(&state, |w, c, _| phone::open_dm(w, c, who))
}

#[tauri::command(async)]
pub async fn phone_send_kickchat(
    state: State<'_, AppState>,
    ai: State<'_, AiState>,
    thread_id: String,
    text: String,
    subject: Option<Subject>,
) -> Result<SendKickChatResult, String> {
    // 1. Run deterministic core engine first (handles seen/ignored, tapping-up, escalation, effects).
    let (mut result, ai_prompt) = with_career(&state, |w, c, _| {
        let res = phone::send_kickchat(w, c, &thread_id, &text, subject)?;
        // Only ask AI to reword a single normal DM reply when AI is configured and reply isn't a system escalation.
        let prompt = if res.status == MsgStatus::Replied && res.replies.len() == 1 && res.replies[0].suggest_meeting.is_none() {
            let reply = &res.replies[0];
            let thread = c.talk.phone.threads.iter().find(|t| t.id == thread_id);
            if let Some(t) = thread {
                if matches!(t.kind, ThreadKind::Direct { .. }) {
                    let who = reply.from;
                    let role = talk::role_text(w, c, who);
                    let club = talk::club_of(w, c, who).and_then(|cid| w.club(cid)).map(|cl| cl.name.clone()).unwrap_or_default();
                    let rel = talk::relations::get(w, c, who, Who::User);
                    let history: Vec<(bool, String)> = t
                        .messages
                        .iter()
                        .rev()
                        .skip(2)
                        .take(6)
                        .rev()
                        .map(|m| (m.from == Who::User, m.text.clone()))
                        .collect();
                    let system = format!(
                        "You are {} ({}{}) replying to the football manager on KickChat (a WhatsApp-like instant messenger). \
                         Trust toward manager: {} (-100 to 100). Write ONE short, natural text message (1-2 sentences, casual phone tone, no quotes or stage directions). \
                         Keep the same intent as this baseline reply: \"{}\"",
                        reply.from_name,
                        role,
                        if club.is_empty() { String::new() } else { format!(" at {club}") },
                        rel.trust,
                        reply.text
                    );
                    Some((reply.id, Request { system, history, user: text.clone(), big: false }))
                } else {
                    None
                }
            } else {
                None
            }
        } else {
            None
        };
        Ok((res, prompt))
    })?;

    // 2. Optionally reword with AI if active; fall back silently to deterministic reply on any error.
    if let Some((reply_id, req)) = ai_prompt {
        if let Ok(comp) = ai::ask(&ai, &req).await {
            let cleaned = comp.text.trim().trim_matches('"').trim().to_string();
            if !cleaned.is_empty() && cleaned.len() <= 320 {
                let _ = with_career(&state, |_, c, _| {
                    if let Some(t) = c.talk.phone.threads.iter_mut().find(|t| t.id == thread_id) {
                        if let Some(m) = t.messages.iter_mut().find(|m| m.id == reply_id) {
                            m.text = cleaned.clone();
                        }
                    }
                    Ok(())
                });
                if let Some(r) = result.replies.first_mut() {
                    r.text = cleaned;
                }
            }
        }
    }

    Ok(result)
}

#[tauri::command(async)]
pub fn phone_mark_read(state: State<AppState>, thread_id: String) -> Result<(), String> {
    with_career(&state, |_, c, _| {
        phone::mark_thread_read(c, &thread_id);
        Ok(())
    })
}

#[tauri::command(async)]
pub fn phone_mark_calls_read(state: State<AppState>) -> Result<(), String> {
    with_career(&state, |_, c, _| {
        phone::mark_calls_read(c);
        Ok(())
    })
}

#[tauri::command(async)]
pub fn phone_set_silent(state: State<AppState>, silent: bool) -> Result<(), String> {
    with_career(&state, |_, c, _| {
        phone::set_silent(c, silent);
        Ok(())
    })
}

#[tauri::command(async)]
pub fn phone_place_call(state: State<AppState>, who: Who, subject: Subject, urgent: bool) -> Result<CallAttemptResult, String> {
    with_career(&state, |w, c, _| phone::place_call(w, c, who, subject, urgent))
}

#[tauri::command(async)]
pub fn phone_answer_incoming(state: State<AppState>) -> Result<CallAttemptResult, String> {
    with_career(&state, |w, c, _| phone::answer_incoming_call(w, c))
}

#[tauri::command(async)]
pub fn phone_decline_incoming(state: State<AppState>, quick_text: Option<String>) -> Result<CallRecord, String> {
    with_career(&state, |w, c, _| phone::decline_incoming_call(w, c, quick_text))
}

#[tauri::command(async)]
pub fn phone_create_group(state: State<AppState>, title: String, topic: String, invitees: Vec<Who>) -> Result<CreateGroupResult, String> {
    with_career(&state, |w, c, _| phone::create_group(w, c, &title, &topic, invitees))
}

#[tauri::command(async)]
pub fn phone_respond_group_invite(state: State<AppState>, invite_id: u32, accept: bool) -> Result<Option<ThreadView>, String> {
    with_career(&state, |w, c, _| phone::respond_group_invite(w, c, invite_id, accept))
}

#[tauri::command(async)]
pub fn phone_search_targets(state: State<AppState>, query: String) -> Result<Vec<WorldTarget>, String> {
    with_career(&state, |w, c, _| Ok(phone::search_world_targets(w, c, &query)))
}

#[tauri::command(async)]
pub fn phone_ask_contact(state: State<AppState>, via: Who, target: Who, target_player: Option<Id>) -> Result<AskContactResult, String> {
    with_career(&state, |w, c, _| phone::ask_for_contact(w, c, via, target, target_player))
}

#[tauri::command(async)]
pub fn phone_save_contact_card(state: State<AppState>, thread_id: String, msg_id: u32) -> Result<ContactEntry, String> {
    with_career(&state, |w, c, _| phone::save_contact_card(w, c, &thread_id, msg_id))
}

#[tauri::command(async)]
pub fn phone_book_meeting(
    state: State<AppState>,
    who: Who,
    subject: Subject,
    thread_id: Option<String>,
    msg_id: Option<u32>,
) -> Result<String, String> {
    with_career(&state, |w, c, _| phone::book_meeting_from_phone(w, c, who, subject, thread_id.as_deref(), msg_id))
}

#[derive(Serialize)]
pub struct ContactCheck {
    pub has_contact: bool,
    pub availability: phone::Availability,
    pub suggested_bridges: Vec<phone::BridgeHint>,
}

#[tauri::command(async)]
pub fn phone_check_contact(state: State<AppState>, who: Who, target_player: Option<Id>) -> Result<ContactCheck, String> {
    with_career(&state, |w, c, _| {
        phone::ensure_initialized(w, c);
        Ok(ContactCheck {
            has_contact: phone::has_contact(w, c, who),
            availability: phone::availability(w, c, who),
            suggested_bridges: phone::suggest_bridges(w, c, who, target_player),
        })
    })
}
