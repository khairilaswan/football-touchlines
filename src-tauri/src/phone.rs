//! Tauri commands for the unified manager's Phone (Contacts, multi-hop contact
//! discovery, KickChat DMs & groups, group invites, and Calls).
//!
//! All game rules (availability, seen/ignored, tapping-up, contact discovery
//! graphs, group accept/reject, face-to-face escalation) live in
//! `fsw_core::talk::phone`. When AI is enabled, KickChat DMs, Group Chats,
//! serious-matter pushbacks, and contact-ask replies are phrased by the LLM
//! with full club/world grounding and thinking/hallucination sanitization,
//! falling back cleanly to deterministic lines when AI is off or fails.

use fsw_ai::{Mode, Request};
use fsw_core::career::{agenda, Career};
use fsw_core::model::{Id, World};
use fsw_core::talk::comms::Subject;
use fsw_core::talk::phone::{
    self, AskContactResult, CallAttemptResult, CallRecord, ContactEntry, CreateGroupResult, MsgStatus, PhoneView, SendKickChatResult, ThreadKind, ThreadView,
    WorldTarget,
};
use fsw_core::talk::{self, grounding, model_text, whereabouts, Who};
use serde::{Deserialize, Serialize};
use tauri::State;

use super::ai::{self, AiState};
use super::{with_career, AppState};

// ------------------------------------------------------------------ LLM helpers

fn club_snapshot(w: &World, c: &Career) -> String {
    let club_name = w.club(c.club_id).map(|cl| cl.name.as_str()).unwrap_or("the club");
    let now = whereabouts::current_minute(c);
    let place = agenda::place(c).title();
    let mut parts = vec![format!("Club: {club_name}. Date: {} ({}). Manager is at: {place}.", c.date, agenda::clock(now))];

    // Next upcoming fixture for the club.
    if let Some(f) = c
        .season
        .fixtures
        .iter()
        .filter(|f| f.date >= c.date && f.result.is_none() && (f.home == c.club_id || f.away == c.club_id))
        .min_by_key(|f| f.date)
    {
        let opp_id = if f.home == c.club_id { f.away } else { f.home };
        let venue = if f.home == c.club_id { "home" } else { "away" };
        if let Some(opp) = w.club(opp_id) {
            parts.push(format!("Next match: vs {} ({venue}) on {}.", opp.name, f.date));
        }
    }

    // Most recent played match for the club.
    if let Some(f) = c
        .season
        .fixtures
        .iter()
        .filter(|f| f.result.is_some() && (f.home == c.club_id || f.away == c.club_id))
        .max_by_key(|f| f.date)
    {
        if let Some(res) = &f.result {
            let opp_id = if f.home == c.club_id { f.away } else { f.home };
            let (us, them) = if f.home == c.club_id { (res.home_goals, res.away_goals) } else { (res.away_goals, res.home_goals) };
            if let Some(opp) = w.club(opp_id) {
                parts.push(format!("Last match: {us}-{them} vs {} on {}.", opp.name, f.date));
            }
        }
    }

    let open_deals = c.market.deals.iter().filter(|d| d.to == c.club_id && d.open()).count();
    if open_deals > 0 {
        parts.push(format!("Active incoming transfer talks: {open_deals}."));
    }

    parts.join(" ")
}

#[derive(Deserialize)]
struct SingleReplyJson {
    reply: String,
}

#[derive(Deserialize)]
struct GroupReplyItem {
    speaker: String,
    text: String,
}

#[derive(Deserialize)]
struct GroupRepliesJson {
    replies: Vec<GroupReplyItem>,
}

/// Cleans raw LLM output: strips `<think>` blocks, extracts JSON if wrapped,
/// removes leading speaker prefixes/quotes, and caps length for WhatsApp-style brevity.
fn clean_chat_line(raw: &str, speaker_name: &str) -> Option<String> {
    let stripped = model_text::strip_thinking(raw);
    let trimmed = stripped.trim();
    if trimmed.is_empty() {
        return None;
    }

    let candidate = if let Some(j) = model_text::find_json::<SingleReplyJson>(trimmed, |r| !r.reply.trim().is_empty()) {
        j.reply
    } else if model_text::looks_like_json_answer(trimmed) {
        return None;
    } else {
        trimmed.to_string()
    };

    let mut line = candidate
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect::<Vec<_>>()
        .join(" ");

    // Strip accidental "Speaker Name: ..." prefix.
    for prefix in [format!("{speaker_name}:"), format!("{speaker_name} -")] {
        if let Some(rest) = line.strip_prefix(&prefix) {
            line = rest.trim().to_string();
        }
    }
    line = line.trim().trim_matches('"').trim_matches('\'').trim().to_string();

    if line.is_empty() || line.len() > 360 {
        return None;
    }
    Some(line)
}

/// Strips any hallucinated person/club names not known to the save or prompt context.
fn ground_text(state: &State<'_, AppState>, context: &str, text: &str) -> String {
    with_career(state, |w, c, _| {
        let bad = grounding::verify(w, c, context, text).err().unwrap_or_default();
        if bad.is_empty() {
            Ok(text.to_string())
        } else {
            Ok(grounding::strip(text, &bad))
        }
    })
    .unwrap_or_else(|_| text.to_string())
}

// ------------------------------------------------------------------ commands

#[tauri::command(async)]
pub fn phone_view(state: State<AppState>) -> Result<PhoneView, String> {
    with_career(&state, |w, c, _| Ok(phone::view(w, c)))
}

#[tauri::command(async)]
pub fn phone_open_dm(state: State<AppState>, who: Who) -> Result<ThreadView, String> {
    with_career(&state, |w, c, _| phone::open_dm(w, c, who))
}

enum KickChatAiPlan {
    Direct {
        reply_id: u32,
        speaker: String,
        req: Request,
    },
    Group {
        /// (msg_id, speaker_name) in order.
        targets: Vec<(u32, String)>,
        req: Request,
    },
}

#[tauri::command(async)]
pub async fn phone_send_kickchat(
    state: State<'_, AppState>,
    ai: State<'_, AiState>,
    thread_id: String,
    text: String,
    subject: Option<Subject>,
) -> Result<SendKickChatResult, String> {
    let ai_enabled = ai.config().mode != Mode::Off;

    // 1. Run deterministic core engine first (seen/ignored, tapping-up, escalation, effects).
    let (mut result, ai_plan) = with_career(&state, |w, c, _| {
        let res = phone::send_kickchat(w, c, &thread_id, &text, subject)?;
        if !ai_enabled || res.status != MsgStatus::Replied || res.replies.is_empty() {
            return Ok((res, None));
        }

        let Some(t) = c.talk.phone.threads.iter().find(|t| t.id == thread_id) else {
            return Ok((res, None));
        };
        let snap = club_snapshot(w, c);
        let skip_tail = 1 + res.replies.len();
        let history: Vec<(bool, String)> = t
            .messages
            .iter()
            .rev()
            .skip(skip_tail)
            .take(8)
            .rev()
            .map(|m| {
                let is_user = m.from == Who::User;
                let line = if is_user {
                    m.text.clone()
                } else {
                    format!("{}: {}", m.from_name, m.text)
                };
                (is_user, line)
            })
            .collect();

        let plan = match &t.kind {
            ThreadKind::Direct { .. } => {
                let reply = &res.replies[0];
                let who = reply.from;
                let role = talk::role_text(w, c, who);
                let club = talk::club_of(w, c, who).and_then(|cid| w.club(cid)).map(|cl| cl.name.clone()).unwrap_or_default();
                let rel = talk::relations::get(w, c, who, Who::User);
                let avail = phone::availability(w, c, who);
                let mood_bit = match who {
                    Who::Player(pid) => format!(" Mood: {} (-100 to 100).", c.talk.mood(pid)),
                    _ => String::new(),
                };
                let escalation_rule = if reply.suggest_meeting.is_some() {
                    "IMPORTANT: This topic is too serious to settle on KickChat. Respond directly to what the manager wrote, but firmly ask to discuss it face to face at the club instead of over text."
                } else {
                    "Respond naturally and directly to whatever the manager actually said (banter, check-in, question, football talk, etc.). Do NOT invent real-world players, clubs, or events that are not in the context."
                };

                let system = format!(
                    "You are {} ({}{}) texting the football manager in a private KickChat DM (WhatsApp-style messenger).\n\
                     {snap}\n\
                     Relationship with manager: trust {} (-100 to 100), respect {}.{mood_bit} Current status: {}.\n\
                     {escalation_rule}\n\
                     Write ONE brief, natural text message (1-2 short sentences, casual phone tone, plain text only, no quotes, no speaker label, no stage directions).",
                    reply.from_name,
                    role,
                    if club.is_empty() { String::new() } else { format!(" at {club}") },
                    rel.trust,
                    rel.respect,
                    avail.label,
                );
                Some(KickChatAiPlan::Direct {
                    reply_id: reply.id,
                    speaker: reply.from_name.clone(),
                    req: Request { system, history, user: text.clone(), big: false },
                })
            }
            _ => {
                // Group chat! Build a single structured JSON prompt so all responding members react naturally to the manager and to each other.
                let mut targets = Vec::new();
                let mut speaker_profiles = Vec::new();
                for r in &res.replies {
                    let who = r.from;
                    let role = talk::role_text(w, c, who);
                    let rel = talk::relations::get(w, c, who, Who::User);
                    let mood_bit = match who {
                        Who::Player(pid) => format!(", mood {}", c.talk.mood(pid)),
                        _ => String::new(),
                    };
                    speaker_profiles.push(format!("- {} ({role}; trust {}{mood_bit})", r.from_name, rel.trust));
                    targets.push((r.id, r.from_name.clone()));
                }

                let system = format!(
                    "You are writing short, realistic WhatsApp-style replies in a football group chat called \"{}\" (topic: {}).\n\
                     {snap}\n\
                     Group members replying right now:\n{}\n\
                     Rules:\n\
                     1. Each listed speaker MUST reply directly and naturally to what the manager actually just wrote (if it's banter/hype like 'woot woot', banter back; if it's 'how's everything?', give a grounded status update in character for their role; if it's a question, answer it).\n\
                     2. Keep each reply to 1 short natural text message (under 25 words), matching each person's role and personality. The second speaker can naturally riff on the first.\n\
                     3. Never invent player names, transfer targets, scores, or facts not mentioned in the context.\n\
                     4. Return ONLY valid JSON in this exact shape: {{\"replies\": [{{\"speaker\": \"Exact Name\", \"text\": \"message\"}}]}}",
                    t.title,
                    t.topic,
                    speaker_profiles.join("\n"),
                );

                Some(KickChatAiPlan::Group {
                    targets,
                    req: Request { system, history, user: text.clone(), big: false },
                })
            }
        };

        Ok((res, plan))
    })?;

    // 2. Ask the LLM and safely apply grounded replies back into state + return payload.
    match ai_plan {
        Some(KickChatAiPlan::Direct { reply_id, speaker, req }) => {
            if let Ok(comp) = ai::ask(&ai, &req).await {
                if let Some(cleaned) = clean_chat_line(&comp.text, &speaker) {
                    let ctx = format!("{}\n{}", req.system, req.user);
                    let grounded = ground_text(&state, &ctx, &cleaned).trim().to_string();
                    if !grounded.is_empty() {
                        let _ = with_career(&state, |_, c, _| {
                            if let Some(t) = c.talk.phone.threads.iter_mut().find(|t| t.id == thread_id) {
                                if let Some(m) = t.messages.iter_mut().find(|m| m.id == reply_id) {
                                    m.text = grounded.clone();
                                }
                            }
                            Ok(())
                        });
                        if let Some(r) = result.replies.first_mut() {
                            r.text = grounded;
                        }
                    }
                }
            }
        }
        Some(KickChatAiPlan::Group { targets, req }) => {
            if let Ok(comp) = ai::ask(&ai, &req).await {
                let stripped = model_text::strip_thinking(&comp.text);
                let ctx = format!("{}\n{}", req.system, req.user);
                if let Some(parsed) = model_text::find_json::<GroupRepliesJson>(&stripped, |g| !g.replies.is_empty()) {
                    let mut updates: Vec<(u32, String)> = Vec::new();
                    for (idx, (msg_id, speaker_name)) in targets.iter().enumerate() {
                        // Match by speaker name (case-insensitive) or positional fallback.
                        let found = parsed
                            .replies
                            .iter()
                            .find(|item| item.speaker.trim().eq_ignore_ascii_case(speaker_name))
                            .or_else(|| parsed.replies.get(idx));
                        if let Some(item) = found {
                            if let Some(cleaned) = clean_chat_line(&item.text, speaker_name) {
                                let grounded = ground_text(&state, &ctx, &cleaned).trim().to_string();
                                if !grounded.is_empty() {
                                    updates.push((*msg_id, grounded));
                                }
                            }
                        }
                    }
                    if !updates.is_empty() {
                        let _ = with_career(&state, |_, c, _| {
                            if let Some(t) = c.talk.phone.threads.iter_mut().find(|t| t.id == thread_id) {
                                for (mid, new_text) in &updates {
                                    if let Some(m) = t.messages.iter_mut().find(|m| m.id == *mid) {
                                        m.text = new_text.clone();
                                    }
                                }
                            }
                            Ok(())
                        });
                        for (mid, new_text) in updates {
                            if let Some(r) = result.replies.iter_mut().find(|r| r.id == mid) {
                                r.text = new_text;
                            }
                        }
                    }
                }
            }
        }
        None => {}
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
pub async fn phone_create_group(
    state: State<'_, AppState>,
    ai: State<'_, AiState>,
    title: String,
    topic: String,
    invitees: Vec<Who>,
) -> Result<CreateGroupResult, String> {
    let ai_enabled = ai.config().mode != Mode::Off;
    let (mut res, prompt_info) = with_career(&state, |w, c, _| {
        let out = phone::create_group(w, c, &title, &topic, invitees)?;
        let info = if ai_enabled {
            out.thread.as_ref().and_then(|tv| {
                let msg = tv.messages.iter().rev().find(|m| !m.system)?;
                let snap = club_snapshot(w, c);
                let role = talk::role_text(w, c, msg.from);
                let req = Request {
                    system: format!(
                        "You are {} ({role}) who just accepted an invite to a new KickChat group named \"{}\" (topic: {}).\n\
                         {snap}\n\
                         Write ONE short, casual 1-sentence opening message welcoming the group in character. Plain text only, no quotes.",
                        msg.from_name, tv.title, tv.topic
                    ),
                    history: Vec::new(),
                    user: format!("Group \"{}\" created.", tv.title),
                    big: false,
                };
                Some((tv.id.clone(), msg.id, msg.from_name.clone(), req))
            })
        } else {
            None
        };
        Ok((out, info))
    })?;

    if let Some((tid, mid, speaker, req)) = prompt_info {
        if let Ok(comp) = ai::ask(&ai, &req).await {
            if let Some(cleaned) = clean_chat_line(&comp.text, &speaker) {
                let grounded = ground_text(&state, &req.system, &cleaned).trim().to_string();
                if !grounded.is_empty() {
                    let _ = with_career(&state, |_, c, _| {
                        if let Some(t) = c.talk.phone.threads.iter_mut().find(|t| t.id == tid) {
                            if let Some(m) = t.messages.iter_mut().find(|m| m.id == mid) {
                                m.text = grounded.clone();
                            }
                        }
                        Ok(())
                    });
                    if let Some(tv) = res.thread.as_mut() {
                        if let Some(m) = tv.messages.iter_mut().find(|m| m.id == mid) {
                            m.text = grounded;
                        }
                    }
                }
            }
        }
    }

    Ok(res)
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
pub async fn phone_ask_contact(
    state: State<'_, AppState>,
    ai: State<'_, AiState>,
    via: Who,
    target: Who,
    target_player: Option<Id>,
) -> Result<AskContactResult, String> {
    let ai_enabled = ai.config().mode != Mode::Off;
    let (mut res, prompt_info) = with_career(&state, |w, c, _| {
        let out = phone::ask_for_contact(w, c, via, target, target_player)?;
        let info = if ai_enabled {
            c.talk.phone.threads.iter().find(|t| t.id == out.thread_id).and_then(|t| {
                let reply_msg = t.messages.last()?;
                if reply_msg.from == Who::User {
                    return None;
                }
                let snap = club_snapshot(w, c);
                let via_role = talk::role_text(w, c, via);
                let target_name = talk::name(w, c, target);
                let outcome_guidance = match out.outcome {
                    "shared" => format!(
                        "You ARE sharing the contact card for {} ({}). Sound helpful and tell the manager to mention your name.",
                        out.card.as_ref().map(|c| c.name.as_str()).unwrap_or(&target_name),
                        out.card.as_ref().map(|c| c.role.as_str()).unwrap_or("contact"),
                    ),
                    "stepping_stone" => format!(
                        "You do NOT have {target_name}'s direct number, so you are sharing a stepping-stone contact card for {} ({}) who is closer to that circle. Tell the manager to reach out to them and drop your name.",
                        out.card.as_ref().map(|c| c.name.as_str()).unwrap_or("a contact"),
                        out.card.as_ref().map(|c| c.role.as_str()).unwrap_or("intermediary"),
                    ),
                    "pending" => format!(
                        "You don't have {target_name}'s number on hand right now, so tell the manager you'll ask around and get back to them in a day or two."
                    ),
                    "refused" => "Politely refuse to share personal contact details right now because trust is low.".into(),
                    _ => format!("Tell the manager honestly you don't know anyone in {target_name}'s circle and suggest asking a scout, agent, or teammate with ties there."),
                };
                let req = Request {
                    system: format!(
                        "You are {} ({via_role}) replying to the manager on KickChat.\n\
                         {snap}\n\
                         {outcome_guidance}\n\
                         Write ONE short, natural text message (1-2 sentences, casual phone tone, plain text only, no quotes, do not invent extra names).",
                        reply_msg.from_name
                    ),
                    history: Vec::new(),
                    user: format!("Manager asked you for contact details for {target_name}."),
                    big: false,
                };
                Some((out.thread_id.clone(), reply_msg.id, reply_msg.from_name.clone(), req))
            })
        } else {
            None
        };
        Ok((out, info))
    })?;

    if let Some((tid, mid, speaker, req)) = prompt_info {
        if let Ok(comp) = ai::ask(&ai, &req).await {
            if let Some(cleaned) = clean_chat_line(&comp.text, &speaker) {
                let ctx = format!("{}\n{}", req.system, req.user);
                let grounded = ground_text(&state, &ctx, &cleaned).trim().to_string();
                if !grounded.is_empty() {
                    let _ = with_career(&state, |_, c, _| {
                        if let Some(t) = c.talk.phone.threads.iter_mut().find(|t| t.id == tid) {
                            if let Some(m) = t.messages.iter_mut().find(|m| m.id == mid) {
                                m.text = grounded.clone();
                            }
                        }
                        Ok(())
                    });
                    res.summary = grounded;
                }
            }
        }
    }

    Ok(res)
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
