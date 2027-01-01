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
    self, AskContactResult, CallAttemptResult, CallRecord, ContactEntry, CreateGroupResult, MsgStatus, PhoneBadge, PhoneView, SendKickChatResult, ThreadKind,
    ThreadView, WorldTarget,
};
use fsw_core::talk::{self, grounding, model_text, whereabouts, Who};
use serde::{Deserialize, Serialize};
use tauri::State;

use super::ai::{self, AiState};
use super::{with_career, with_career_mut, with_career_read, AppState};

// ------------------------------------------------------------------ LLM helpers

fn club_snapshot(w: &World, c: &Career) -> String {
    let club_name = w.club(c.club_id).map(|cl| cl.name.as_str()).unwrap_or("the club");
    let now = whereabouts::current_minute(c);
    let place = whereabouts::manager_location_phrase(w, c);
    let mut parts = vec![format!(
        "Club: {club_name}. Right now it is {}, {}. The manager is currently {place}.",
        talk::date_with_weekday(c.date),
        agenda::clock(now)
    )];

    // Next / today's fixture for the club with explicit relative timing and venue.
    if let Some(line) = talk::relative_match_line(w, c) {
        parts.push(line);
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

/// Accent-folding lowercase name normalization so "Sebastián" matches "Sebastian".
fn normalize_name(s: &str) -> String {
    s.trim()
        .to_lowercase()
        .chars()
        .map(|c| match c {
            'á' | 'à' | 'â' | 'ä' | 'ã' | 'å' | 'ā' => 'a',
            'é' | 'è' | 'ê' | 'ë' | 'ē' => 'e',
            'í' | 'ì' | 'î' | 'ï' | 'ī' => 'i',
            'ó' | 'ò' | 'ô' | 'ö' | 'õ' | 'ø' | 'ō' => 'o',
            'ú' | 'ù' | 'û' | 'ü' | 'ū' => 'u',
            'ñ' => 'n',
            'ç' | 'ć' | 'č' => 'c',
            'š' | 'ś' => 's',
            'ž' | 'ź' | 'ż' => 'z',
            'ł' => 'l',
            'ý' | 'ÿ' => 'y',
            other => other,
        })
        .filter(|c| c.is_alphanumeric() || c.is_whitespace())
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// True when two group chat replies are identical or near-identical paraphrases.
fn is_near_duplicate(a: &str, b: &str) -> bool {
    let na = normalize_name(a);
    let nb = normalize_name(b);
    if na.is_empty() || nb.is_empty() {
        return false;
    }
    if na == nb || na.contains(&nb) || nb.contains(&na) {
        return true;
    }
    let wa: std::collections::HashSet<&str> = na.split_whitespace().collect();
    let wb: std::collections::HashSet<&str> = nb.split_whitespace().collect();
    let min_len = wa.len().min(wb.len());
    if min_len == 0 {
        return false;
    }
    let overlap = wa.intersection(&wb).count();
    (overlap as f32 / min_len as f32) >= 0.72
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
pub fn phone_badge(state: State<AppState>) -> Result<PhoneBadge, String> {
    with_career_read(&state, "phone_badge", |_, c, _| Ok(phone::badge(c)))
}

#[tauri::command(async)]
pub fn phone_view(state: State<AppState>) -> Result<PhoneView, String> {
    if let Some(view) = with_career_read(&state, "phone_view", |w, c, _| {
        Ok(phone::is_ready(c).then(|| phone::view_read(w, c)))
    })? {
        return Ok(view);
    }
    with_career_mut(&state, "phone_view", |w, c, _| Ok(phone::view(w, c)))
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
    let eff = ai.effective();
    let ai_enabled = eff.mode != Mode::Off;
    let budget = fsw_ai::gateway::prompt_budget(&eff, 4096);
    let max_hist = eff.advanced.history_turns.map(|n| n as usize).unwrap_or(8).min(if budget < 2200 { 4 } else { 8 });
    let max_group_facts = if budget < 1400 {
        1
    } else if budget < 2200 {
        2
    } else {
        3
    };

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
            .take(max_hist)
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

        let recent_texts: Vec<&str> = history.iter().rev().take(4).map(|(_, s)| s.as_str()).collect();

        let plan = match &t.kind {
            ThreadKind::Direct { .. } => {
                let reply = &res.replies[0];
                let who = reply.from;
                let focus = talk::role_brief::BriefFocus::for_conversation(w, c, who, subject, None, &recent_texts, &text);
                let mut brief = talk::role_brief::build_focused(w, c, who, focus);
                if budget < 1800 && brief.facts.len() > 4 {
                    brief.facts.truncate(4);
                }
                let rel = talk::relations::get(w, c, who, Who::User);
                let avail = phone::availability(w, c, who);
                let mood_bit = match who {
                    Who::Player(pid) => format!(" Mood: {} (-100 to 100).", c.talk.mood(pid)),
                    _ => String::new(),
                };
                let escalation_rule = if reply.suggest_meeting.is_some() {
                    "IMPORTANT: This topic is too serious to settle on KickChat. Respond directly to what the manager wrote, but firmly ask to discuss it face to face at the club instead of over text."
                } else {
                    "Respond naturally and directly to whatever the manager actually said (banter, check-ins, questions, recommendations). Match their tone: on a casual hello or check-in, reply warmly without reciting unsolicited transfer targets, loan lists, contracts, or stats. ONLY mention player names, clubs, injuries, recall dates, bids, or facts grounded in your Role-specific facts or chat history — never invent fictional people, diagnoses, plans, or tasks you supposedly finished, and if questioned, clarify honestly instead of doubling down."
                };

                // Outsiders (agents, journalists, external players/staff, guardians) only see public date/time,
                // NEVER private club match-prep context that tricks them into talking like a club insider!
                let world_context = if brief.insider {
                    let npc_where = whereabouts::describe_now(w, c, who).map(|s| format!("\n{s}")).unwrap_or_default();
                    format!("{snap}{npc_where}")
                } else {
                    format!("Right now it is {}, {}.", talk::date_with_weekday(c.date), agenda::clock(whereabouts::current_minute(c)))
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
                    req: Request { system, history, user: text.clone(), big: false, json_mode: false },
                })
            }
            _ => {
                // Short acks ("ok", "thanks", "👍") stay as crisp instant emoji/short acks without spawning a full tactical LLM briefing!
                if phone::is_short_ack(&text) {
                    None
                } else {
                    // Group chat! Give EACH responding speaker their own RoleBrief lens & top role-specific facts
                    // so a Scout talks scouting, a Board/DoF talks budgets/deals, an Agent talks their clients, etc.
                    let mut targets = Vec::new();
                    let mut speaker_profiles = Vec::new();
                    let mut any_insider = false;
                    let group_topic = (!t.topic.trim().is_empty()).then_some(t.topic.as_str());
                    for r in &res.replies {
                        let who = r.from;
                        let focus = talk::role_brief::BriefFocus::for_conversation(w, c, who, subject, group_topic, &recent_texts, &text);
                        let brief = talk::role_brief::build_focused(w, c, who, focus);
                        if brief.insider {
                            any_insider = true;
                        }
                        let rel = talk::relations::get(w, c, who, Who::User);
                        let mood_bit = match who {
                            Who::Player(pid) => format!(", mood {}", c.talk.mood(pid)),
                            _ => String::new(),
                        };
                        let top_facts: Vec<String> = brief.facts.iter().take(max_group_facts).cloned().collect();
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
                        format!("Right now it is {}, {}.", talk::date_with_weekday(c.date), agenda::clock(whereabouts::current_minute(c)))
                    };

                    let system = format!(
                        "You are writing short, realistic WhatsApp-style replies in a football group chat called \"{}\" (topic: {}).\n\
                         {world_context}\n\
                         Group members replying right now (each MUST stay strictly inside their own role lens):\n{}\n\
                         Rules:\n\
                         1. Each listed speaker MUST write a UNIQUE message from their own distinct role/perspective — NEVER repeat, copy, or closely paraphrase another speaker's reply.\n\
                         2. Reply directly and naturally to what the manager actually just wrote AND stay in each person's job lane (e.g. a scout talks targets/shortlists/profiles, a DoF/board talks budgets/deals, a physio talks injuries, an agent pitches their own clients and never says 'we' for the club).\n\
                         3. If asked outside their lane, politely deflect to the right department unless the manager insists or they have high trust and offer a brief personal caveat.\n\
                         4. Keep each reply to 1 short natural text message (under 28 words). The second speaker should add a different angle or riff briefly on the first.\n\
                         5. Match the manager's register (on a casual hello, keep it natural without dumping unsolicited targets, loan lists, or stats). Never invent player names, transfer targets, scores, recall dates, diagnoses, or facts not listed above; if questioned, clarify honestly instead of doubling down.\n\
                         6. Return ONLY valid JSON in this exact shape: {{\"replies\": [{{\"speaker\": \"Exact Name\", \"text\": \"message\"}}]}}",
                        t.title,
                        t.topic,
                        speaker_profiles.join("\n"),
                    );

                    Some(KickChatAiPlan::Group {
                        targets,
                        req: Request { system, history, user: text.clone(), big: false, json_mode: true },
                    })
                }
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
                    let mut grounded = ground_text(&state, &ctx, &cleaned).trim().to_string();
                    let temporal_fix = with_career(&state, |w, c, _| {
                        Ok(grounding::temporal_match_issue_plain(w, c, &ctx, &grounded))
                    })
                    .ok()
                    .flatten();
                    if let Some(correction) = temporal_fix {
                        let retry_req = Request {
                            system: format!("{}\n{}", req.system, correction),
                            history: req.history.clone(),
                            user: req.user.clone(),
                            big: req.big,
                            json_mode: req.json_mode,
                        };
                        if let Ok(retry_comp) = ai::ask(&ai, &retry_req).await {
                            if let Some(retry_clean) = clean_chat_line(&retry_comp.text, &speaker) {
                                let retry_ctx = request_context(&retry_req);
                                let retry_grounded = ground_text(&state, &retry_ctx, &retry_clean).trim().to_string();
                                if !retry_grounded.is_empty() {
                                    grounded = retry_grounded;
                                }
                            }
                        }
                    }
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
                let mut ctx = request_context(&req);
                let mut parsed_opt = model_text::find_json::<GroupRepliesJson>(&stripped, |g| !g.replies.is_empty());
                if let Some(parsed) = &parsed_opt {
                    let combined: String = parsed.replies.iter().map(|r| r.text.as_str()).collect::<Vec<_>>().join(" ");
                    let temporal_fix = with_career(&state, |w, c, _| {
                        Ok(grounding::temporal_match_issue(w, c, &ctx, &combined))
                    })
                    .ok()
                    .flatten();
                    if let Some(correction) = temporal_fix {
                        let retry_req = Request {
                            system: format!("{}\n{}", req.system, correction),
                            history: req.history.clone(),
                            user: req.user.clone(),
                            big: req.big,
                            json_mode: req.json_mode,
                        };
                        if let Ok(retry_comp) = ai::ask(&ai, &retry_req).await {
                            let retry_stripped = model_text::strip_thinking(&retry_comp.text);
                            if let Some(retry_parsed) = model_text::find_json::<GroupRepliesJson>(&retry_stripped, |g| !g.replies.is_empty()) {
                                ctx = request_context(&retry_req);
                                parsed_opt = Some(retry_parsed);
                            }
                        }
                    }
                }
                if let Some(parsed) = parsed_opt {
                    let mut used_indices = std::collections::HashSet::<usize>::new();
                    let mut accepted_texts: Vec<String> = Vec::new();
                    let mut updates: Vec<(u32, String)> = Vec::new();
                    let mut drop_ids: Vec<u32> = Vec::new();

                    // First pass: exact accent-insensitive speaker match (strictly 1-to-1, never reusing an index!).
                    let mut matched: Vec<Option<usize>> = vec![None; targets.len()];
                    for (t_idx, (_, speaker_name)) in targets.iter().enumerate() {
                        let target_norm = normalize_name(speaker_name);
                        if let Some(p_idx) = parsed.replies.iter().enumerate().find_map(|(i, item)| {
                            (!used_indices.contains(&i) && normalize_name(&item.speaker) == target_norm).then_some(i)
                        }) {
                            used_indices.insert(p_idx);
                            matched[t_idx] = Some(p_idx);
                        }
                    }
                    // Second pass: partial (surname/first name) match for any remaining speakers.
                    for (t_idx, (_, speaker_name)) in targets.iter().enumerate() {
                        if matched[t_idx].is_some() {
                            continue;
                        }
                        let target_norm = normalize_name(speaker_name);
                        if let Some(p_idx) = parsed.replies.iter().enumerate().find_map(|(i, item)| {
                            if used_indices.contains(&i) {
                                return None;
                            }
                            let sp_norm = normalize_name(&item.speaker);
                            let overlaps = !sp_norm.is_empty()
                                && (target_norm.contains(&sp_norm)
                                    || sp_norm.contains(&target_norm)
                                    || target_norm.split_whitespace().any(|tok| tok.len() >= 3 && sp_norm.split_whitespace().any(|st| st == tok)));
                            overlaps.then_some(i)
                        }) {
                            used_indices.insert(p_idx);
                            matched[t_idx] = Some(p_idx);
                        }
                    }
                    // Third pass: assign any remaining UNUSED reply (never duplicating an already-used entry).
                    for (t_idx, _) in targets.iter().enumerate() {
                        if matched[t_idx].is_some() {
                            continue;
                        }
                        if let Some(p_idx) = (0..parsed.replies.len()).find(|i| !used_indices.contains(i)) {
                            used_indices.insert(p_idx);
                            matched[t_idx] = Some(p_idx);
                        }
                    }

                    for (t_idx, (msg_id, speaker_name)) in targets.iter().enumerate() {
                        let Some(p_idx) = matched[t_idx] else {
                            // LLM chose fewer speakers — prune the extra placeholder so we don't show a canned/duplicate line.
                            drop_ids.push(*msg_id);
                            continue;
                        };
                        let item = &parsed.replies[p_idx];
                        let Some(cleaned) = clean_chat_line(&item.text, speaker_name) else {
                            drop_ids.push(*msg_id);
                            continue;
                        };
                        let grounded = ground_text(&state, &ctx, &cleaned).trim().to_string();
                        if grounded.is_empty() || accepted_texts.iter().any(|prev| is_near_duplicate(prev, &grounded)) {
                            // Never allow two speakers in a group chat to post duplicate or near-identical replies!
                            drop_ids.push(*msg_id);
                            continue;
                        }
                        accepted_texts.push(grounded.clone());
                        updates.push((*msg_id, grounded));
                    }

                    if !updates.is_empty() {
                        let _ = with_career(&state, |_, c, _| {
                            if let Some(t) = c.talk.phone.threads.iter_mut().find(|t| t.id == thread_id) {
                                for (mid, new_text) in &updates {
                                    if let Some(m) = t.messages.iter_mut().find(|m| m.id == *mid) {
                                        m.text = new_text.clone();
                                    }
                                }
                                if !drop_ids.is_empty() {
                                    t.messages.retain(|m| !drop_ids.contains(&m.id));
                                }
                            }
                            Ok(())
                        });
                        for (mid, new_text) in updates {
                            if let Some(r) = result.replies.iter_mut().find(|r| r.id == mid) {
                                r.text = new_text;
                            }
                        }
                        if !drop_ids.is_empty() {
                            result.replies.retain(|r| !drop_ids.contains(&r.id));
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
                let brief = talk::role_brief::build_focused(w, c, msg.from, talk::role_brief::BriefFocus::casual());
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
                    json_mode: false,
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
                let brief = talk::role_brief::build_focused(w, c, via, talk::role_brief::BriefFocus::casual());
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
                    json_mode: false,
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
