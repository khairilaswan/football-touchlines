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

    if line.is_empty() {
        return None;
    }
    if line.len() > 680 {
        let clipped: String = line.chars().take(660).collect();
        line = match clipped.rfind(|c| c == '.' || c == '!' || c == '?') {
            Some(pos) if pos > 120 => clipped[..=pos].trim().to_string(),
            _ => format!("{}…", clipped.trim_end()),
        };
    }
    Some(line)
}

fn request_context(req: &Request) -> String {
    let hist = req.history.iter().map(|(_, t)| t.as_str()).collect::<Vec<_>>().join("\n");
    format!("{}\n{hist}\n{}", req.system, req.user)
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
                let brief = talk::role_brief::build(w, c, who);
                let rel = talk::relations::get(w, c, who, Who::User);
                let avail = phone::availability(w, c, who);
                let mood_bit = match who {
                    Who::Player(pid) => format!(" Mood: {} (-100 to 100).", c.talk.mood(pid)),
                    _ => String::new(),
                };
                let escalation_rule = if reply.suggest_meeting.is_some() {
                    "IMPORTANT: This topic is too serious to settle on KickChat. Respond directly to what the manager wrote, but firmly ask to discuss it face to face at the club instead of over text."
                } else {
                    "Respond naturally and directly to whatever the manager actually said (banter, recommendations, questions, check-ins). ONLY mention player names, clubs, or facts grounded in your Role-specific facts or chat history — never invent fictional people or clubs."
                };

                // Outsiders (agents, journalists, external players/staff, guardians) only see public date/time,
                // NEVER private club match-prep context that tricks them into talking like a club insider!
                let world_context = if brief.insider {
                    snap.clone()
                } else {
                    format!("Date: {} ({}).", c.date, agenda::clock(whereabouts::current_minute(c)))
                };

                let system = format!(
                    "You are texting the football manager in a private KickChat DM (WhatsApp-style messenger).\n\
                     {}\n\
                     {world_context}\n\
                     Relationship with manager: trust {} (-100 to 100), respect {}.{mood_bit} Current status: {}.\n\
                     {escalation_rule}\n\
                     Write ONE brief, natural text message (1-2 short sentences, casual phone tone, plain text only, no quotes, no speaker label, no stage directions).",
                    brief.render_block(),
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
                // Group chat! Give EACH responding speaker their own RoleBrief lens & top role-specific facts
                // so a Scout talks scouting, a Board/DoF talks budgets/deals, an Agent talks their clients, etc.
                let mut targets = Vec::new();
                let mut speaker_profiles = Vec::new();
                let mut any_insider = false;
                for r in &res.replies {
                    let who = r.from;
                    let brief = talk::role_brief::build(w, c, who);
                    if brief.insider {
                        any_insider = true;
                    }
                    let rel = talk::relations::get(w, c, who, Who::User);
                    let mood_bit = match who {
                        Who::Player(pid) => format!(", mood {}", c.talk.mood(pid)),
                        _ => String::new(),
                    };
                    let top_facts: Vec<String> = brief.facts.iter().take(3).cloned().collect();
                    let facts_block = if top_facts.is_empty() {
                        String::new()
                    } else {
                        format!("\n    {}", top_facts.join("\n    "))
                    };
                    speaker_profiles.push(format!(
                        "- {} [{}] (trust {}{mood_bit}): {}{facts_block}",
                        r.from_name,
                        if brief.insider { "Club insider" } else { "OUTSIDER — never say 'we' for the club" },
                        rel.trust,
                        brief.group_lens,
                    ));
                    targets.push((r.id, r.from_name.clone()));
                }

                let world_context = if any_insider {
                    snap.clone()
                } else {
                    format!("Date: {} ({}).", c.date, agenda::clock(whereabouts::current_minute(c)))
                };

                let system = format!(
                    "You are writing short, realistic WhatsApp-style replies in a football group chat called \"{}\" (topic: {}).\n\
                     {world_context}\n\
                     Group members replying right now (each MUST stay strictly inside their own role lens):\n{}\n\
                     Rules:\n\
                     1. Each listed speaker MUST reply directly and naturally to what the manager actually just wrote AND stay in their own job lane (e.g. a scout talks targets/shortlists/profiles, a DoF/board talks budgets/deals, a physio talks injuries, an agent pitches their own clients and never says 'we' for the club).\n\
                     2. If asked outside their lane, politely deflect to the right department unless the manager insists or they have high trust and offer a brief personal caveat.\n\
                     3. Keep each reply to 1 short natural text message (under 28 words). The second speaker can naturally riff on the first.\n\
                     4. Never invent player names, transfer targets, scores, or facts not listed above.\n\
                     5. Return ONLY valid JSON in this exact shape: {{\"replies\": [{{\"speaker\": \"Exact Name\", \"text\": \"message\"}}]}}",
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
                    let ctx = request_context(&req);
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
                let ctx = request_context(&req);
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
                let brief = talk::role_brief::build(w, c, msg.from);
                let world_ctx = if brief.insider { club_snapshot(w, c) } else { format!("Date: {}.", c.date) };
                let req = Request {
                    system: format!(
                        "{}\n\
                         You just accepted an invite to a new KickChat group named \"{}\" (topic: {}).\n\
                         {world_ctx}\n\
                         Write ONE short, casual 1-sentence opening message welcoming the group in character. Plain text only, no quotes.",
                        brief.affiliation, tv.title, tv.topic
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
                let brief = talk::role_brief::build(w, c, via);
                let world_ctx = if brief.insider { club_snapshot(w, c) } else { format!("Date: {}.", c.date) };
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
                        "{}\n\
                         You are replying to the manager on KickChat.\n\
                         {world_ctx}\n\
                         {outcome_guidance}\n\
                         Write ONE short, natural text message (1-2 sentences, casual phone tone, plain text only, no quotes, do not invent extra names).",
                        brief.affiliation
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
