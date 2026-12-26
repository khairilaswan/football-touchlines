//! Conversation polish, sidebar intelligence, confidentiality/leaks,
//! async "Quick word" messages, and brief tunnel/training-ground micro-encounters.

use serde::{Deserialize, Serialize};

use super::chat::{Approach, Conversation, Kind, LogKind, Outcome};
use super::comms::{CommitKind, CommitStatus, Method, Subject};
use super::facts::{Draft, Group, Scope, Topic, Truth};
use super::memory::{self, Kind as MemKind};
use super::prompt::{personality, Prompt};
use super::room::is_running_low;
use super::{name, relations, role_text, Who};
use crate::career::{market, Career};
use crate::model::{Id, SquadRole, StaffRole, World};
use crate::rng::{hash_str, Rng};

// ------------------------------------------------------------------ meter & resolution

/// Context-aware header status replacing the one-size-fits-all patience countdown bar.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct ConversationMeter {
    /// "reception" | "deal" | "working" | "room" | "micro"
    pub mode: String,
    /// Left label, e.g. "Reception", "Deal mood", "Working session", "Room mood".
    pub label: String,
    /// Right qualitative state, e.g. "Engaged", "Listening", "Guarded", "Ready to wrap up".
    pub state: String,
    /// Visual tone: "good" | "neutral" | "warn" | "bad"
    pub tone: String,
    /// Bidirectional gauge fill (0..=100), None when no bar should be shown (working/micro).
    pub fill_pct: Option<u8>,
    /// Tooltip explaining how this meter moves.
    pub tip: String,
}

/// Resolution status of the main issue/request behind a conversation.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Resolution {
    #[default]
    None,
    Open,
    Deferred,
    Settled,
}

impl Resolution {
    pub fn label(self) -> &'static str {
        match self {
            Resolution::None => "",
            Resolution::Open => "Open",
            Resolution::Deferred => "Deferred",
            Resolution::Settled => "Settled",
        }
    }
}

/// True when a conversation is a collaborative working session with own club staff
/// (no turn-countdown patience drain on normal questions).
pub fn is_working_session(world: &World, career: &Career, conv: &Conversation) -> bool {
    if conv.micro || matches!(conv.kind, Kind::Press { .. }) {
        return false;
    }
    if let Some(room) = &conv.room {
        // Club/staff meetings where all members are own club staff.
        return !room.members.is_empty()
            && room.members.iter().all(|m| match m.who {
                Who::Staff(id) => world.staff.iter().any(|s| s.id == id && s.club_id == Some(career.club_id)),
                _ => false,
            });
    }
    if conv.working_session {
        return true;
    }
    match conv.kind {
        Kind::Staff { staff } => world.staff.iter().any(|s| s.id == staff && s.club_id == Some(career.club_id)),
        _ => false,
    }
}

/// Computes the context-aware meter for `ConversationView`.
pub fn build_meter(world: &World, career: &Career, conv: &Conversation) -> Option<ConversationMeter> {
    if matches!(conv.kind, Kind::Press { .. }) || conv.presser.is_some() {
        return None;
    }
    if conv.micro {
        return Some(ConversationMeter {
            mode: "micro".into(),
            label: conv.micro_label.clone().unwrap_or_else(|| "Quick exchange".into()),
            state: if conv.open { "In passing".into() } else { "Wrapped up".into() },
            tone: "neutral".into(),
            fill_pct: None,
            tip: "A brief passing exchange — no patience timer and takes no diary time.".into(),
        });
    }
    let user_turns = conv.turns.iter().filter(|t| t.user).count();
    let working = is_working_session(world, career, conv);
    let is_room = conv.room.is_some();
    let is_deal = matches!(conv.kind, Kind::Agent { .. } | Kind::ClubRep { .. });

    // Bidirectional reception score (0..=100) driven by tension & mood rather than pure turn countdown.
    // Neutral starts at 75; warmth pushes up toward 100; tension/strain pulls down toward 0.
    let mut score: i32 = 75 - conv.tension * 10 - i32::from(conv.strain) * 18;
    if conv.mood_moved > 0 {
        score += (conv.mood_moved * 3).min(20);
    } else if conv.mood_moved < 0 {
        score += (conv.mood_moved * 3).max(-25);
    }
    if conv.patience == 0 && conv.tension <= 1 && conv.strain <= 1 {
        score = score.max(55);
    }
    let fill = score.clamp(5, 100) as u8;

    let closed_state = if conv.ended_by_them {
        if conv.tension <= 1 { "Wrapped up warmly" } else { "They ended it" }
    } else if conv.refused.is_some() {
        "Refused to talk"
    } else if conv.walked_out {
        "You walked out"
    } else {
        "Finished"
    };

    if working && !is_room {
        let (state, tone) = if !conv.open {
            (closed_state.to_string(), if conv.tension >= 2 { "warn" } else { "neutral" })
        } else if conv.strain > 0 {
            (capital(conv.state.as_deref().unwrap_or("Wants to wrap up")), if conv.tension <= 1 { "neutral" } else { "warn" })
        } else if conv.tension >= 3 {
            ("Growing tense".into(), "bad")
        } else if conv.tension >= 1 {
            ("Guarded".into(), "warn")
        } else if conv.mood_moved >= 2 || conv.tension <= -1 {
            ("Engaged".into(), "good")
        } else {
            ("Working together".into(), "good")
        };
        return Some(ConversationMeter {
            mode: "working".into(),
            label: "Working session".into(),
            state,
            tone: tone.into(),
            fill_pct: None,
            tip: "Collaborative staff session — asking questions does not drain a timer. Only harsh criticism or friction creates tension.".into(),
        });
    }

    let low = is_running_low(conv.patience, conv.patience_max, user_turns, conv.tension);
    let (state, tone) = if !conv.open {
        (closed_state.to_string(), if conv.ended_by_them && conv.tension >= 2 { "bad" } else { "neutral" })
    } else if conv.strain > 0 {
        let s = conv.state.as_deref().unwrap_or("wants to wrap up");
        let t = if s == "ready to wrap up" {
            "good"
        } else if s == "sulking" || s == "stormed out" {
            "bad"
        } else {
            "warn"
        };
        (capital(s), t)
    } else if conv.tension >= 3 {
        ("Frustrated".into(), "bad")
    } else if conv.tension >= 2 {
        ("Growing tense".into(), "warn")
    } else if low && conv.tension <= 0 {
        ("Checking the clock".into(), "neutral")
    } else if low {
        ("Wearing thin".into(), "warn")
    } else if conv.resolution == Resolution::Settled {
        ("Satisfied".into(), "good")
    } else if conv.mood_moved >= 2 || conv.tension <= -1 {
        ("Engaged".into(), "good")
    } else if conv.tension == 1 {
        ("Guarded".into(), "warn")
    } else {
        ("Listening".into(), "good")
    };

    let (mode, label, tip) = if is_room {
        (
            "room",
            "Room mood",
            "Reflects how the room is taking the meeting. Raising agenda items refreshes focus; repeating yourself or antagonising people builds tension. Good meetings wrap up warmly with no penalty.",
        )
    } else if is_deal {
        (
            "deal",
            "Deal mood",
            "How receptive the other side is to negotiating. Realistic structures and promises keep them engaged; insulting offers or stalling raise walk-away risk.",
        )
    } else {
        (
            "reception",
            "Reception",
            "How well the conversation is landing. Productive talks stay open and wrap up warmly; repeating yourself, a poor setting, or upsetting them builds tension.",
        )
    };

    Some(ConversationMeter {
        mode: mode.into(),
        label: label.into(),
        state,
        tone: tone.into(),
        fill_pct: Some(fill),
        tip: tip.into(),
    })
}

fn capital(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        None => String::new(),
        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
    }
}

/// Determines initial issue/topic tracking when a conversation opens.
pub fn initial_resolution(world: &World, career: &Career, kind: Kind, with: Who, subject: Subject, request: Option<u32>, micro: bool) -> (Resolution, Option<String>) {
    if micro || matches!(kind, Kind::Press { .. }) {
        return (Resolution::None, None);
    }
    if let Some(req_id) = request {
        if let Some(r) = career.talk.comms.requests.iter().find(|r| r.id == req_id) {
            let label = match r.subject {
                Subject::Contract => "Contract talks",
                Subject::Welfare => "Personal welfare",
                Subject::Discipline => "Discipline",
                Subject::Transfer => "Transfer request",
                Subject::Performance => "Form & playing time",
                Subject::Leave => "Time off",
                Subject::Training => "Training",
                _ => "Their request",
            };
            return (Resolution::Open, Some(label.into()));
        }
    }
    match subject {
        Subject::Contract => return (Resolution::Open, Some("Contract terms".into())),
        Subject::Transfer => return (Resolution::Open, Some("Transfer stance".into())),
        Subject::Welfare => return (Resolution::Open, Some("Welfare".into())),
        Subject::Discipline => return (Resolution::Open, Some("Discipline".into())),
        Subject::Leave => return (Resolution::Open, Some("Time off".into())),
        _ => {}
    }
    if let Who::Player(pid) = with {
        if world.player(pid).is_some_and(|p| p.club_id == Some(career.club_id)) && career.talk.mood(pid) <= -25 {
            return (Resolution::Open, Some("Clearing the air".into()));
        }
    }
    (Resolution::None, None)
}

/// Updates `conv.resolution` after an exchange based on verdict, promises, actions, or tone.
pub(crate) fn update_resolution(
    conv: &mut Conversation,
    v_resolved: Option<&str>,
    a: Approach,
    o: &Outcome,
    made_promise_or_action: bool,
    said_lower: &str,
) {
    if conv.resolution == Resolution::None && v_resolved.is_none() {
        return;
    }
    if let Some(res) = v_resolved {
        match res {
            "settled" => {
                conv.resolution = Resolution::Settled;
                if conv.resolution_note.is_none() {
                    conv.resolution_note = Some("Topic".into());
                }
                return;
            }
            "deferred" => {
                if conv.resolution != Resolution::Settled {
                    conv.resolution = Resolution::Deferred;
                }
                return;
            }
            "open" => {
                conv.resolution = Resolution::Open;
                return;
            }
            _ => {}
        }
    }
    if made_promise_or_action || o.concession > 0 || o.fee_adj <= -2 || o.interest_adj >= 4 {
        conv.resolution = Resolution::Settled;
        return;
    }
    let user_turns = conv.turns.iter().filter(|t| t.user).count() + 1;
    let positive_turn = o.mood >= 2 || o.trust >= 2 || o.respect >= 2 || o.squad >= 2;
    if positive_turn && user_turns >= 2 {
        conv.resolution = Resolution::Settled;
        return;
    }
    if conv.resolution == Resolution::Open
        && (matches!(a, Approach::Reassure)
            || said_lower.contains("revisit")
            || said_lower.contains("next week")
            || said_lower.contains("give it time")
            || said_lower.contains("wait and see"))
        && o.mood >= 0
        && o.trust >= 0
    {
        conv.resolution = Resolution::Deferred;
    }
}

// ------------------------------------------------------------------ standing & history sidebar card

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct PromiseBadge {
    pub text: String,
    pub due_label: Option<String>,
    pub overdue: bool,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct StandingCard {
    pub who_name: String,
    pub trust_label: String,
    pub respect_label: String,
    pub regard: Option<String>,
    pub promises: Vec<PromiseBadge>,
    pub memories: Vec<String>,
    pub tells: Vec<String>,
}

fn trust_word(t: i8) -> &'static str {
    match t {
        50.. => "Strong trust",
        20..=49 => "Warm",
        -10..=19 => "Neutral",
        -35..=-11 => "Wary",
        _ => "Distrusts you",
    }
}

fn respect_word(r: i8) -> &'static str {
    match r {
        45.. => "High respect",
        15..=44 => "Respects you",
        -10..=14 => "Measured",
        -35..=-11 => "Sceptical",
        _ => "Little respect",
    }
}

/// Builds the sidebar "Standing & History" card for `who`.
pub fn build_standing(world: &World, career: &Career, who: Who) -> Option<StandingCard> {
    if matches!(who, Who::User | Who::Journalist(_) | Who::Referee(_)) {
        return None;
    }
    let rel = relations::get(world, career, who, Who::User);
    let regard = match career.talk.regard_of(who) {
        1 => Some("Counts you as favoured personnel".into()),
        -1 => Some("Counts you as disliked personnel".into()),
        _ => None,
    };
    let promises: Vec<PromiseBadge> = career
        .talk
        .comms
        .commitments
        .iter()
        .filter(|c| c.who == who && c.kind == CommitKind::Promise && c.status == CommitStatus::Open)
        .take(4)
        .map(|c| {
            let (due_label, overdue) = match c.due {
                Some(d) => {
                    let days = career.date.days_until(d);
                    if days < 0 {
                        (Some(format!("{}d overdue", -days)), true)
                    } else if days == 0 {
                        (Some("Due today".into()), false)
                    } else {
                        (Some(format!("{days}d left")), false)
                    }
                }
                None => (None, false),
            };
            PromiseBadge { text: super::chat::capitalise(&memory::humanize_snake_tokens(&c.text)), due_label, overdue }
        })
        .collect();

    let memories: Vec<String> = memory::top(career, who, &[Who::User], 3).into_iter().map(|m| m.line()).collect();

    // Discovered personality tells: unlock organically once you have history with them.
    let prior_talks = career.talk.conversations.iter().filter(|c| c.with == who && !c.turns.is_empty()).count();
    let unlocked = prior_talks >= 1 || rel.trust.abs() >= 10 || rel.respect.abs() >= 10 || !memories.is_empty();
    let mut tells = Vec::new();
    if unlocked {
        if let Some(p) = personality(world, who) {
            if p.professionalism >= 72 {
                tells.push("Model professional — takes direct honesty well".into());
            } else if p.professionalism <= 32 {
                tells.push("Casual streak — dislikes heavy lectures".into());
            }
            if p.temperament <= 35 {
                tells.push("Fiery temperament — bristles at blunt criticism".into());
            } else if p.temperament >= 75 {
                tells.push("Level-headed — stays calm under tough feedback".into());
            }
            if p.loyalty >= 72 {
                tells.push("Loyal — values kept promises and discretion".into());
            } else if p.loyalty <= 32 {
                tells.push("Self-interested — word may leak if things sour".into());
            }
            if p.ambition >= 75 {
                tells.push("Highly ambitious — responds to big club targets".into());
            }
            if p.controversy >= 68 {
                tells.push("Outspoken — quick to talk if frustrated".into());
            }
            if p.honesty >= 72 && tells.len() < 3 {
                tells.push("Straight-talker — hates evasion or empty spin".into());
            }
        }
        if let Who::Agent(aid) = who {
            if let Some(a) = world.agents.iter().find(|x| x.id == aid) {
                if a.negotiation >= 70 && tells.len() < 3 {
                    tells.push("Hard negotiator — lowball bids harden his stance".into());
                }
                if a.greed >= 70 && tells.len() < 3 {
                    tells.push("Money-first — bonuses and wages carry most weight".into());
                }
            }
        }
        tells.truncate(3);
    }

    Some(StandingCard {
        who_name: name(world, career, who),
        trust_label: trust_word(rel.trust).into(),
        respect_label: respect_word(rel.respect).into(),
        regard,
        promises,
        memories,
        tells,
    })
}

// ------------------------------------------------------------------ persuasion / deal priorities card

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct DealPriority {
    pub label: String,
    /// "addressed" | "open" | "concern"
    pub status: String,
    pub detail: String,
}

/// Builds the live "What they care about" priorities card for deal/persuasion talks.
pub fn build_priorities(world: &World, career: &Career, conv: &Conversation) -> Vec<DealPriority> {
    let mut out = Vec::new();
    let user_text: String = conv.turns.iter().filter(|t| t.user).map(|t| t.text.to_lowercase()).collect::<Vec<_>>().join(" ");
    let mentioned = |words: &[&str]| words.iter().any(|w| user_text.contains(w));

    match conv.kind {
        Kind::ClubRep { player, club } => {
            let Some(p) = world.player(player) else { return out };
            let ours = p.club_id == Some(career.club_id);
            let asking = market::asking_price(world, career, p);
            let adj = career.talk.fee_adj(player);
            if !ours {
                let draft = conv.deal_snapshot.as_ref().and_then(|d| d.offer_draft.as_ref());
                let draft_close = draft.is_some_and(|d| !d.loan && d.fee >= (asking * 9) / 10);
                let fee_status = if adj <= -3 || draft_close {
                    "addressed"
                } else if adj >= 3 {
                    "concern"
                } else {
                    "open"
                };
                let fee_detail = if draft_close {
                    format!("Draft £{:.1}m is close to their ~£{:.1}m asking", draft.unwrap().fee as f64 / 1_000_000.0, asking as f64 / 1_000_000.0)
                } else if adj < 0 {
                    format!("Valuation ~£{:.1}m (softened {adj}%)", asking as f64 / 1_000_000.0)
                } else if adj > 0 {
                    format!("Valuation ~£{:.1}m (hardened +{adj}%)", asking as f64 / 1_000_000.0)
                } else {
                    format!("Seeking ~£{:.1}m upfront", asking as f64 / 1_000_000.0)
                };
                out.push(DealPriority { label: "Transfer fee".into(), status: fee_status.into(), detail: fee_detail });

                let draft_structured = draft.is_some_and(|d| d.installments > 1 || d.sell_on_pct > 0 || d.loan);
                let struct_mentioned = draft_structured
                    || conv.used.contains(&Approach::SellProject)
                    || mentioned(&["instalment", "installment", "sell-on", "sell on", "clause", "bonus", "loan"]);
                out.push(DealPriority {
                    label: "Deal structure".into(),
                    status: if struct_mentioned { "addressed" } else { "open" }.into(),
                    detail: if draft_structured {
                        "Structured terms active in Offer Form".into()
                    } else if struct_mentioned {
                        "Instalments / sell-on discussed".into()
                    } else {
                        "Open to instalments or sell-on clause".into()
                    },
                });

                let rep_rel = relations::get(world, career, conv.with, Who::User);
                let _ = club;
                out.push(DealPriority {
                    label: "Club rapport".into(),
                    status: if rep_rel.trust >= 15 || conv.used.contains(&Approach::Flatter) {
                        "addressed"
                    } else if rep_rel.trust <= -15 {
                        "concern"
                    } else {
                        "open"
                    }
                    .into(),
                    detail: if rep_rel.trust >= 15 {
                        "Good faith between clubs".into()
                    } else if rep_rel.trust <= -15 {
                        "Wary of your approach".into()
                    } else {
                        "Wants respectful, direct dealings".into()
                    },
                });
            }
        }
        Kind::Agent { player } => {
            let Some(p) = world.player(player) else { return out };
            let ours = p.club_id == Some(career.club_id);
            let soft = career.talk.softening.get(&player).copied().unwrap_or(0);
            let boost = career.talk.interest_boost(player);
            let wage_status = if soft > 0 || conv.negotiation.is_some() {
                "addressed"
            } else if conv.used.contains(&Approach::Hardball) && conv.tension >= 2 {
                "concern"
            } else {
                "open"
            };
            out.push(DealPriority {
                label: "Wage & bonuses".into(),
                status: wage_status.into(),
                detail: if soft > 0 {
                    format!("Softened demand by {soft}%")
                } else {
                    "Holding out for strong personal terms".into()
                },
            });

            let role_pitched = conv.promised
                || conv.used.contains(&Approach::SellProject)
                || mentioned(&["starter", "starting", "first team", "key player", "role", "minutes", "play every"]);
            out.push(DealPriority {
                label: "Playing time & role".into(),
                status: if role_pitched { "addressed" } else { "open" }.into(),
                detail: if role_pitched {
                    "Clear football pathway pitched".into()
                } else {
                    "Wants guarantees on squad standing".into()
                },
            });

            if !ours {
                let project_ok = boost >= 4 || mentioned(&["project", "ambition", "europe", "title", "promotion", "trophy"]);
                out.push(DealPriority {
                    label: "Club project".into(),
                    status: if project_ok {
                        "addressed"
                    } else if boost <= -4 {
                        "concern"
                    } else {
                        "open"
                    }
                    .into(),
                    detail: if boost > 0 {
                        format!("Client interest lifted (+{boost})")
                    } else if boost < 0 {
                        format!("Client cooled off ({boost})")
                    } else {
                        "Weighing up your club's trajectory".into()
                    },
                });
            }
        }
        Kind::Guardian { player } => {
            let Some(p) = world.player(player) else { return out };
            let pathway = conv.used.contains(&Approach::SellProject) || mentioned(&["pathway", "academy", "first team", "develop", "coach", "minutes"]);
            let welfare = conv.used.contains(&Approach::Reassure) || mentioned(&["education", "school", "welfare", "family", "support", "care"]);
            out.push(DealPriority {
                label: "Development pathway".into(),
                status: if pathway { "addressed" } else { "open" }.into(),
                detail: if pathway {
                    format!("Clear plan shared for {}", p.person.first_name)
                } else {
                    "Wants a clear route to senior football".into()
                },
            });
            out.push(DealPriority {
                label: "Welfare & education".into(),
                status: if welfare { "addressed" } else { "open" }.into(),
                detail: if welfare {
                    "Reassured about off-pitch care".into()
                } else {
                    "Protective about schooling and settling in".into()
                },
            });
        }
        Kind::Player { player } => {
            let Some(p) = world.player(player) else { return out };
            let external = p.club_id != Some(career.club_id);
            if external || conv.subject == Subject::Contract || conv.subject == Subject::Transfer {
                let boost = career.talk.interest_boost(player);
                let role_ok = conv.promised || mentioned(&["role", "starter", "starting", "system", "tactics", "minutes", "play"]);
                out.push(DealPriority {
                    label: "Tactical role & minutes".into(),
                    status: if role_ok { "addressed" } else { "open" }.into(),
                    detail: if role_ok {
                        "Discussed how he fits your XI".into()
                    } else {
                        "Wants to know where he fits in your side".into()
                    },
                });
                if external {
                    out.push(DealPriority {
                        label: "Appetite to join".into(),
                        status: if boost >= 4 {
                            "addressed"
                        } else if boost <= -4 {
                            "concern"
                        } else {
                            "open"
                        }
                        .into(),
                        detail: if boost > 0 {
                            format!("Warming to the move (+{boost})")
                        } else if boost < 0 {
                            format!("Unsure about the move ({boost})")
                        } else {
                            "Still weighing up his options".into()
                        },
                    });
                } else {
                    let mood = career.talk.mood(player);
                    out.push(DealPriority {
                        label: "Contract commitment".into(),
                        status: if conv.negotiation.is_some() || mentioned(&["new deal", "new contract", "extension", "pay rise"]) {
                            "addressed"
                        } else if mood <= -25 {
                            "concern"
                        } else {
                            "open"
                        }
                        .into(),
                        detail: if conv.negotiation.is_some() {
                            "Formal contract talks opened".into()
                        } else if mood <= -25 {
                            "Unhappy — needs reassurance before signing".into()
                        } else {
                            "Listening to what you envision next".into()
                        },
                    });
                }
            }
        }
        _ => {}
    }
    out
}

// ------------------------------------------------------------------ delta micro-reasons

/// Produces parallel short micro-reasons (matching `deltas` by index) explaining *why* each stat moved.
pub(crate) fn delta_reasons(
    world: &World,
    conv: &Conversation,
    o: &Outcome,
    deltas: &[(String, i32)],
    made_promise: bool,
    strained: bool,
) -> Vec<String> {
    let p = personality(world, conv.with);
    let pro = p.map(|x| x.professionalism).unwrap_or(50);
    let temp = p.map(|x| x.temperament).unwrap_or(50);
    let phone = conv.method == Method::Phone;

    deltas
        .iter()
        .map(|(label, val)| {
            let pos = if label == "Asking %" { *val < 0 } else { *val > 0 };
            match label.as_str() {
                "Morale" => {
                    if made_promise && pos {
                        "Lifted by a concrete promise".into()
                    } else if o.key == "criticise_pro" {
                        "Model pro — took tough feedback constructively".into()
                    } else if o.key == "criticise_hot" || (!pos && temp <= 35) {
                        "Fiery temperament — feedback stung".into()
                    } else if strained && !pos {
                        "Tired of the talk dragging on".into()
                    } else if pos && conv.fit >= 1.15 {
                        "Face-to-face setting landed well".into()
                    } else if pos {
                        "Receptive to your message".into()
                    } else {
                        "Did not take that well".into()
                    }
                }
                "Relationship" => {
                    if made_promise && pos {
                        "Backed your words with commitment".into()
                    } else if o.key == "repeat" && !pos {
                        "Felt you were repeating yourself".into()
                    } else if phone && conv.fit < 0.85 && !pos {
                        "Phone call felt impersonal for this topic".into()
                    } else if strained && !pos {
                        "Pushed past their wrap-up cue".into()
                    } else if pos {
                        "Warmed to your honesty and tone".into()
                    } else {
                        "Friction dented trust".into()
                    }
                }
                "Respect" => {
                    if pos && pro >= 70 {
                        "Professional mindset — respected your clarity".into()
                    } else if pos {
                        "Saw firm, decisive leadership".into()
                    } else if o.key == "repeat" {
                        "Sounded unsure going over old ground".into()
                    } else {
                        "Questioned your handling of it".into()
                    }
                }
                "Squad Morale" => {
                    if pos {
                        "Message landed across the dressing room".into()
                    } else {
                        "Dressing room did not buy that line".into()
                    }
                }
                "Board" => {
                    if pos {
                        "Reassured the board's confidence".into()
                    } else {
                        "Raised concern in the boardroom".into()
                    }
                }
                "Asking %" => {
                    if pos {
                        "Pitch softened their club's valuation".into()
                    } else {
                        "Approach hardened their asking price".into()
                    }
                }
                "Interest" => {
                    if pos {
                        "Role and project pitch boosted eagerness".into()
                    } else {
                        "Pitch cooled their appetite to move".into()
                    }
                }
                _ => String::new(),
            }
        })
        .collect()
}

// ------------------------------------------------------------------ "+ Bring into room" candidates

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct BringInCandidate {
    pub who: Who,
    pub name: String,
    pub role: String,
    pub group: String,
}

/// People at your club who can be pulled straight into an open conversation.
pub fn bring_in_candidates(world: &World, career: &Career, conv: &Conversation) -> Vec<BringInCandidate> {
    if !conv.open || conv.micro || matches!(conv.kind, Kind::Press { .. }) {
        return Vec::new();
    }
    let already = |w: Who| -> bool {
        if w == conv.with {
            return true;
        }
        conv.room.as_ref().is_some_and(|r| r.members.iter().any(|m| m.who == w))
    };
    let mut out = Vec::new();
    // Key club staff first (assistant, physio, scout, DoF, analyst, coaches).
    let mut staff: Vec<&crate::model::Staff> = world.staff.iter().filter(|s| s.club_id == Some(career.club_id)).collect();
    staff.sort_by_key(|s| match s.role {
        StaffRole::AssistantManager => 0,
        StaffRole::DirectorOfFootball | StaffRole::TechnicalDirector => 1,
        StaffRole::Physio => 2,
        StaffRole::Scout => 3,
        StaffRole::Analyst => 4,
        _ => 5,
    });
    for s in staff {
        let w = Who::Staff(s.id);
        if !already(w) {
            out.push(BringInCandidate {
                who: w,
                name: s.person.full_name(),
                role: role_text(world, career, w),
                group: "Staff".into(),
            });
        }
    }
    // Senior squad players (captain & top ability first).
    let mut players: Vec<&crate::model::Player> = world
        .squad(career.club_id)
        .filter(|p| p.squad == SquadRole::Senior)
        .collect();
    players.sort_by_key(|p| std::cmp::Reverse(p.ability));
    for p in players.into_iter().take(18) {
        let w = Who::Player(p.id);
        if !already(w) {
            out.push(BringInCandidate {
                who: w,
                name: p.person.full_name(),
                role: format!("{:?}", p.position),
                group: "Squad".into(),
            });
        }
    }
    out
}

// ------------------------------------------------------------------ confidentiality, leaks & ripples

/// True if the manager explicitly asked to keep the conversation confidential.
pub fn mentions_confidential(text: &str) -> bool {
    let t = text.to_lowercase();
    [
        "keep this private",
        "keep it private",
        "between us",
        "between you and me",
        "confidential",
        "off the record",
        "don't tell anyone",
        "keep this quiet",
        "stays in this room",
    ]
    .iter()
    .any(|p| t.contains(p))
}

/// Applies post-conversation confidentiality checks, gossip leaks, and dressing-room ripples.
/// Returns optional summary notes to append to the conversation log.
pub fn apply_ripples_and_leaks(world: &World, career: &mut Career, conv: &Conversation) -> Vec<(LogKind, String)> {
    let mut out = Vec::new();
    if matches!(conv.kind, Kind::Press { .. }) || conv.room.is_some() {
        return out;
    }
    let club = career.club_id;
    let who = conv.with;
    let p = personality(world, who);
    let loyalty = p.map(|x| x.loyalty).unwrap_or(50);
    let honesty = p.map(|x| x.honesty).unwrap_or(50);
    let temp = p.map(|x| x.temperament).unwrap_or(50);
    let controversy = p.map(|x| x.controversy).unwrap_or(50);
    let heated = conv.mood_moved <= -3 || conv.walked_out || conv.tension >= 3;
    let great = conv.mood_moved >= 3 && conv.tension <= 0 && !conv.walked_out;
    let mut rng = Rng::new(career.seed ^ hash_str(&format!("ripple-{}-{}", conv.id, career.date.to_days())));

    if heated {
        // Discreet people honour confidentiality; gossipy or fiery ones may leak it.
        let leak_chance: f64 = match (conv.confidential, loyalty <= 42 || honesty <= 38 || controversy >= 68) {
            (true, false) => 0.05,
            (true, true) => 0.45,
            (false, true) => 0.65,
            (false, false) => if temp <= 35 { 0.35 } else { 0.15 },
        };
        let leaked = rng.chance(leak_chance);
        if conv.confidential && !leaked {
            out.push((LogKind::Info, format!("{} kept the exchange private.", conv.with_name)));
        } else if leaked {
            let short = format!("Word got around that you and {} had a tense exchange.", conv.with_name);
            let mut dressing = Draft::new(Topic::Morale, Scope::Group(Group::Dressing(club)), 3, short.clone())
                .about(who)
                .about(Who::User)
                .club(club);
            dressing.truth = Truth::True;
            career.talk.add(career.date, dressing);

            let public_leak = controversy >= 60 || temp <= 38 || matches!(who, Who::Agent(_));
            if public_leak {
                let leak_text = format!("you and {} clashed behind closed doors at the training ground.", conv.with_name);
                let mut pub_draft = Draft::new(Topic::Morale, Scope::Public, 3, leak_text)
                    .about(who)
                    .about(Who::User)
                    .club(club);
                pub_draft.truth = Truth::Rumour;
                career.talk.add(career.date, pub_draft);
                out.push((
                    LogKind::Warning,
                    if conv.confidential {
                        format!("Despite your request for privacy, word of the clash with {} leaked to the press.", conv.with_name)
                    } else {
                        format!("Word of your heated exchange with {} leaked out to the media.", conv.with_name)
                    },
                ));
            } else {
                out.push((
                    LogKind::Warning,
                    if conv.confidential {
                        format!("Despite asking for discretion, word of the clash with {} spread in the dressing room.", conv.with_name)
                    } else {
                        format!("Word of the disagreement with {} travelled around the dressing room.", conv.with_name)
                    },
                ));
            }
        }
    } else if great && !conv.confidential {
        // Winning over a squad leader ripples positively to teammates.
        if let Who::Player(pid) = who {
            if let Some(pl) = world.player(pid) {
                if pl.club_id == Some(club) && (pl.hidden.personality.self_confidence >= 70 || (pl.squad == SquadRole::Senior && pl.ability >= 75)) {
                    let teammates: Vec<Id> = world
                        .squad(club)
                        .filter(|t| t.id != pid && t.squad == SquadRole::Senior)
                        .take(3)
                        .map(|t| t.id)
                        .collect();
                    for tid in &teammates {
                        career.talk.shift_mood(*tid, 1);
                    }
                    if !teammates.is_empty() {
                        out.push((
                            LogKind::Info,
                            format!("Your positive talk with {} lifted spirits among the dressing room.", conv.with_name),
                        ));
                    }
                }
            }
        }
    }
    out
}

// ------------------------------------------------------------------ async "Quick word"

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct QuickWordPreset {
    pub id: String,
    pub label: String,
    pub text: String,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct QuickWordReply {
    pub who: Who,
    pub who_name: String,
    pub who_role: String,
    pub sent: String,
    pub reply: String,
    pub by_ai: bool,
    pub deltas: Vec<(String, i32)>,
    pub delta_reasons: Vec<String>,
    pub note: Option<String>,
}

/// Tailored 1-line quick-word presets for a contact.
pub fn quick_word_presets(world: &World, career: &Career, who: Who) -> Vec<QuickWordPreset> {
    let _ = world;
    match who {
        Who::Player(pid) => {
            let injured = career.players.get(&pid).is_some_and(|s| s.injury_days > 0);
            let mut list = vec![
                QuickWordPreset { id: "praise".into(), label: "Great shift".into(), text: "Great shift out there — keep that level up.".into() },
                QuickWordPreset { id: "encourage".into(), label: "Keep your head up".into(), text: "Keep your head up — your chance is coming, keep working hard.".into() },
                QuickWordPreset { id: "sharp".into(), label: "Stay sharp".into(), text: "Stay focused this week, I'm counting on you.".into() },
            ];
            if injured {
                list.insert(
                    0,
                    QuickWordPreset { id: "recover".into(), label: "Check on recovery".into(), text: "How's the recovery coming along? Don't rush it, we need you right.".into() },
                );
            }
            list
        }
        Who::Staff(_) => vec![
            QuickWordPreset { id: "thanks".into(), label: "Good work".into(), text: "Good work this week — appreciate the preparation.".into() },
            QuickWordPreset { id: "update".into(), label: "Quick update?".into(), text: "Anything urgent I should have on my radar before tomorrow?".into() },
            QuickWordPreset { id: "catchup".into(), label: "Let's sync later".into(), text: "Let's catch up briefly at the training ground later.".into() },
        ],
        Who::Owner(_) => vec![
            QuickWordPreset { id: "reassure".into(), label: "Reassure board".into(), text: "Quick update — the squad is focused and we're working hard to hit our targets.".into() },
            QuickWordPreset { id: "thanks".into(), label: "Thank for backing".into(), text: "Just wanted to say thanks for your backing — it makes a real difference.".into() },
        ],
        Who::Agent(_) => vec![
            QuickWordPreset { id: "checkin".into(), label: "Keep in touch".into(), text: "Just touching base — hope your client is settled and happy.".into() },
            QuickWordPreset { id: "talksoon".into(), label: "Let's talk soon".into(), text: "Let's pick up contract talks properly later this week.".into() },
        ],
        _ => vec![
            QuickWordPreset { id: "hello".into(), label: "Quick check-in".into(), text: "Just checking in — hope all is well.".into() },
        ],
    }
}

/// Builds a lightweight single-turn prompt to voice a Quick Word reply via AI.
pub fn quick_word_prompt(world: &World, career: &Career, who: Who, text: &str) -> Prompt {
    let rel = relations::get(world, career, who, Who::User);
    let focus = super::role_brief::BriefFocus::for_conversation(world, career, who, None, None, &[], text);
    let brief = super::role_brief::build_focused(world, career, who, focus);
    let now_line = super::whereabouts::describe_now(world, career, who)
        .unwrap_or_else(|| super::whereabouts::now_clock_line(world, career));
    let match_line = if brief.insider {
        super::relative_match_line(world, career).map(|m| format!("\n{m}")).unwrap_or_default()
    } else {
        String::new()
    };
    let top_facts: Vec<String> = brief
        .facts
        .iter()
        .filter(|l| !(brief.insider && (l.starts_with("- MATCHDAY TODAY") || l.starts_with("- MATCH ALREADY PLAYED TODAY") || l.starts_with("- NEXT MATCH ("))))
        .take(3)
        .cloned()
        .collect();
    let facts_block = if top_facts.is_empty() {
        String::new()
    } else {
        format!("\nRole facts:\n{}", top_facts.join("\n"))
    };
    let system = format!(
        "{}\n{}\n{now_line}{match_line}\nYou just received a brief passing message / text from the manager (trust: {}, respect: {}).{facts_block}\n\
         Reply naturally in ONE short sentence (under 24 words), strictly in character for your role. Match their tone (on a casual check-in, do not recite unsolicited target lists, loans, or stats) and never invent injuries, recall dates, bids, or tasks not stated above. No markdown, no quotes, no JSON — just your spoken 1-line reply.",
        brief.affiliation,
        brief.boundary_rule,
        trust_word(rel.trust),
        respect_word(rel.respect)
    );
    let user = format!("Manager: {}", text.trim());
    let tokens = super::prompt::estimate(&system) + super::prompt::estimate(&user);
    Prompt { system, history: vec![], user, tokens, big: false }
}

/// Applies an async Quick Word (zero diary time, light realistic deltas, daily diminishing returns).
pub fn apply_quick_word(
    world: &World,
    career: &mut Career,
    who: Who,
    text: &str,
    ai_reply: Option<String>,
) -> Result<QuickWordReply, String> {
    let clean = text.trim();
    if clean.is_empty() {
        return Err("Write a quick message first.".into());
    }
    let who_name = name(world, career, who);
    let who_role = role_text(world, career, who);
    let tl = clean.to_lowercase();
    let positive = ["great", "well done", "proud", "thanks", "thank", "appreciate", "recover", "head up", "counting on", "good work", "brilliant", "backing", "focused", "settled"]
        .iter()
        .any(|w| tl.contains(w));
    let negative = ["poor", "terrible", "useless", "unacceptable", "disappoint", "sloppy", "lazy", "dropped", "awful", "not good enough"]
        .iter()
        .any(|w| tl.contains(w));

    // Soft daily diminishing returns if manager sends multiple quick messages to the same person today.
    let key = format!("qw:{}:{}", who.key(), career.date.to_days());
    let already_today = career.talk.facts.iter().any(|f| f.date == career.date && f.about.contains(&who) && f.text.contains("quick word"));

    let mut deltas: Vec<(String, i32)> = Vec::new();
    let mut reasons: Vec<String> = Vec::new();
    let mut note: Option<String> = None;

    if already_today {
        note = Some("Already checked in today — kept it brief with no extra shift.".into());
    } else if negative {
        if let Who::Player(pid) = who {
            career.talk.shift_mood(pid, -2);
            deltas.push(("Morale".into(), -2));
            reasons.push("Harsh quick message stung without a sit-down talk".into());
        }
        relations::adjust(career, who, Who::User, -1, 0, 0);
        deltas.push(("Relationship".into(), -1));
        reasons.push("Curt message felt abrupt".into());
    } else if positive {
        if let Who::Player(pid) = who {
            career.talk.shift_mood(pid, 2);
            deltas.push(("Morale".into(), 2));
            reasons.push("Appreciated the quick personal check-in".into());
        }
        relations::adjust(career, who, Who::User, 1, 0, 0);
        deltas.push(("Relationship".into(), 1));
        reasons.push("Small touchpoints build rapport".into());
    } else {
        relations::adjust(career, who, Who::User, 1, 0, 0);
        deltas.push(("Relationship".into(), 1));
        reasons.push("Good to stay in touch".into());
    }

    let seed = hash_str(&format!("{key}-{clean}"));
    let fallback = match (who, positive, negative) {
        (Who::Player(_), _, true) => pick_str(&["Message received, boss. Let's talk properly in person.", "Fair enough, gaffer. I'll show you on the pitch."], seed),
        (Who::Player(_), true, _) => pick_str(&["Cheers, boss — means a lot. Ready when you need me.", "Appreciate that, gaffer! Feeling sharp.", "Thanks, boss. I'll keep grafting."], seed),
        (Who::Player(_), false, false) => pick_str(&["Got it, boss. See you at training.", "All good, gaffer — catch you soon."], seed),
        (Who::Staff(_), _, true) => pick_str(&["Understood, boss. I'll tighten that up.", "Noted. Happy to go through it properly in the office."], seed),
        (Who::Staff(_), true, _) => pick_str(&["Anytime, boss — we're all pulling in the same direction.", "Appreciate it! I'll keep you posted if anything comes up."], seed),
        (Who::Staff(_), false, false) => pick_str(&["All steady from my end, boss — nothing urgent right now.", "Got it, I'll have everything ready for when we next meet."], seed),
        (Who::Owner(_), _, _) => pick_str(&["Thanks for the update. Keep pushing.", "Good to hear from you — let's keep the momentum going."], seed),
        (Who::Agent(_), _, _) => pick_str(&["Appreciate you reaching out. My door's always open when you want to talk terms.", "Good to hear from you — let's speak properly soon."], seed),
        _ => "Thanks for the message — speak soon.",
    };

    let (reply, by_ai) = match ai_reply.map(|s| s.trim().trim_matches('"').to_string()).filter(|s| !s.is_empty()) {
        Some(r) => (r, true),
        None => (fallback.into(), false),
    };

    if !already_today {
        career.talk.add(
            career.date,
            Draft::new(Topic::Conversation, Scope::Private, 1, format!("Had a quick word with {who_name}."))
                .about(who)
                .about(Who::User)
                .club(career.club_id),
        );
        if positive {
            memory::note(world, career, who, MemKind::Talk, &[Who::User], "sent a quick encouraging word", 1, 2);
        } else if negative {
            memory::note(world, career, who, MemKind::Criticism, &[Who::User], "sent a curt message", -1, 2);
        }
    }

    Ok(QuickWordReply { who, who_name, who_role, sent: clean.into(), reply, by_ai, deltas, delta_reasons: reasons, note })
}

fn pick_str<'a>(opts: &[&'a str], seed: u64) -> &'a str {
    opts[(seed % opts.len() as u64) as usize]
}

// ------------------------------------------------------------------ tunnel & training-ground micro-encounters

/// A spontaneous, atmospheric 1–2 exchange encounter (zero diary time, no patience bar).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct MicroEncounter {
    pub id: String,
    pub setting: String,
    pub title: String,
    pub teaser: String,
    pub who: Who,
    pub who_name: String,
    pub who_role: String,
    pub opener: String,
    pub subject: Subject,
}

/// Generates 1–3 grounded passing encounters around the training ground / physio room / corridor.
pub fn ground_encounters(world: &World, career: &Career) -> Vec<MicroEncounter> {
    if !career.seat.at_club() {
        return Vec::new();
    }
    let mut out = Vec::new();
    let club = career.club_id;
    let is_injured = |pid: Id| career.players.get(&pid).is_some_and(|s| s.injury_days > 0);

    // 1. Injured player in the physio room.
    if let Some(p) = world
        .squad(club)
        .filter(|p| p.squad == SquadRole::Senior && is_injured(p.id))
        .max_by_key(|p| p.ability)
    {
        let days = career.players.get(&p.id).map(|s| s.injury_days).unwrap_or(7);
        let name_s = p.person.full_name();
        out.push(MicroEncounter {
            id: format!("physio-{}", p.id),
            setting: "Physio room".into(),
            title: format!("Passing {} in the physio room", p.person.last_name),
            teaser: format!("About {days}d left in rehab — a quick word goes a long way."),
            who: Who::Player(p.id),
            who_name: name_s,
            who_role: format!("{:?} · Injured", p.position),
            opener: "Morning, boss. Just finishing rehab — itching to get back out on the grass.".into(),
            subject: Subject::Welfare,
        });
    }

    // 2. Restless / unhappy player lingering in the corridor.
    if let Some(p) = world
        .squad(club)
        .filter(|p| p.squad == SquadRole::Senior && career.talk.mood(p.id) <= -20 && !is_injured(p.id))
        .min_by_key(|p| career.talk.mood(p.id))
    {
        let name_s = p.person.full_name();
        out.push(MicroEncounter {
            id: format!("corridor-{}", p.id),
            setting: "Training corridor".into(),
            title: format!("Catch {} after training", p.person.last_name),
            teaser: "Looked frustrated heading off the pitch — grab 30 seconds with him.".into(),
            who: Who::Player(p.id),
            who_name: name_s,
            who_role: format!("{:?}", p.position),
            opener: "Boss — got a second? I've been biting my tongue all session, just want to know where I stand.".into(),
            subject: Subject::Performance,
        });
    }

    // 3. Youngster staying late on the training pitch.
    if let Some(p) = world
        .squad(club)
        .filter(|p| world.age(&p.person) <= 20 && !is_injured(p.id))
        .max_by_key(|p| p.hidden.personality.professionalism)
    {
        let name_s = p.person.full_name();
        out.push(MicroEncounter {
            id: format!("pitch-{}", p.id),
            setting: "Training pitch".into(),
            title: format!("{} staying late for extra reps", p.person.last_name),
            teaser: "Still out on the grass working on his touch after everyone went in.".into(),
            who: Who::Player(p.id),
            who_name: name_s,
            who_role: format!("{:?} · Youth prospect", p.position),
            opener: "Just getting a few extra touches in before the light goes, gaffer — anything you want me focusing on?".into(),
            subject: Subject::Training,
        });
    }

    out.truncate(3);
    out
}

/// Generates 1–2 post-match tunnel micro-encounters from the completed match snapshot / player ratings.
pub fn tunnel_encounters(world: &World, career: &Career, top_player: Option<Id>, low_player: Option<Id>, subbed_player: Option<Id>, won: bool, lost: bool) -> Vec<MicroEncounter> {
    let mut out = Vec::new();
    if let Some(pid) = top_player {
        if let Some(p) = world.player(pid) {
            if p.club_id == Some(career.club_id) {
                let opener = if won {
                    "What a shift from the boys, gaffer! Buzzing after that one."
                } else {
                    "Gave everything out there, boss — frustrating not to take all three points."
                };
                out.push(MicroEncounter {
                    id: format!("tunnel-star-{pid}"),
                    setting: "Match tunnel".into(),
                    title: format!("Catch {} in the tunnel", p.person.last_name),
                    teaser: "Standout performance today — share a quick word heading down the tunnel.".into(),
                    who: Who::Player(pid),
                    who_name: p.person.full_name(),
                    who_role: format!("{:?}", p.position),
                    opener: opener.into(),
                    subject: Subject::Performance,
                });
            }
        }
    }
    let frustrated = subbed_player.filter(|id| Some(*id) != top_player).or(low_player.filter(|id| Some(*id) != top_player));
    if let Some(pid) = frustrated {
        if let Some(p) = world.player(pid) {
            if p.club_id == Some(career.club_id) {
                let opener = if lost {
                    "Sorry about that one, boss. I know I can be way better than what I showed today."
                } else {
                    "Didn't want to come off, gaffer — felt like I still had a goal in me."
                };
                out.push(MicroEncounter {
                    id: format!("tunnel-sub-{pid}"),
                    setting: "Match tunnel".into(),
                    title: format!("Pull {} aside in the tunnel", p.person.last_name),
                    teaser: if lost { "Head is down walking off the pitch." } else { "Tossed his bib heading into the tunnel." }.into(),
                    who: Who::Player(pid),
                    who_name: p.person.full_name(),
                    who_role: format!("{:?}", p.position),
                    opener: opener.into(),
                    subject: Subject::Performance,
                });
            }
        }
    }
    out
}
