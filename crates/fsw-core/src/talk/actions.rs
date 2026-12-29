//! Management actions taken in the middle of a conversation: open contract
//! talks, grant time off, make a promise, put a player on the list, send a
//! scout. Each one is logged in the conversation, so promises and things
//! done are always visible, and promises are tracked until they come due.

use serde::{Deserialize, Serialize};

use super::chat::{self, ConversationView, Kind, LogEntry, LogKind};
use super::comms::{self, CommitKind, Subject};
use super::mentions::MentionKind;
use super::{negotiate, relations, Who};
use crate::career::market;
use crate::career::Career;
use crate::model::{Id, World};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Action {
    /// Open the contract negotiation.
    Negotiate,
    /// Give a player days off.
    GrantLeave {
        days: u8,
    },
    /// Promise a new contract offer within a month.
    PromiseContract,
    /// Promise not to sell him before the window shuts.
    PromiseNoSale,
    TransferList,
    RemoveFromList,
    ScoutPlayer {
        player: Id,
    },
    ScoutClub {
        club: Id,
    },
    /// Ask the player to stay back for an extra training session today.
    ExtraTraining,
    /// Ask the player to share a post/photo on KickFeed (he may accept or decline).
    RequestKickfeedPost,
    /// Add a mentioned external player to the transfer shortlist.
    ShortlistPlayer {
        player: Id,
    },
    /// Promise a staff member a pay rise / improved contract.
    PromiseStaffRaise,
    /// Promise an external player's agent to submit a formal transfer bid within 14 days.
    PromiseBid,
    /// Promise a selling club's negotiator to submit an improved transfer offer within 3 days.
    PromiseHoldOffer,
    /// Call a club staff member or player into your office / training ground during a phone call.
    Summon,
}

/// An action the screen can offer, and whether it can be used now.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct ActionDef {
    pub action: Action,
    pub label: String,
    pub hint: String,
    /// A popup to show before doing it: "contract" or "leave".
    pub popup: Option<&'static str>,
    pub enabled: bool,
    pub why_not: Option<String>,
}

fn target_player(conv: &chat::Conversation) -> Option<Id> {
    match conv.kind {
        Kind::Player { player } | Kind::Agent { player } | Kind::ClubRep { player, .. } => Some(player),
        _ => None,
    }
}

fn def(action: Action, label: impl Into<String>, hint: impl Into<String>, popup: Option<&'static str>, blocked: Option<String>) -> ActionDef {
    ActionDef { action, label: label.into(), hint: hint.into(), popup, enabled: blocked.is_none(), why_not: blocked }
}

fn has_open(career: &Career, who: Who, prefix: &str) -> bool {
    career.talk.comms.commitments.iter().any(|c| c.who == who && c.status == comms::CommitStatus::Open && c.text.starts_with(prefix))
}

/// The actions that fit this conversation.
pub fn available(world: &World, career: &Career, conv: &chat::Conversation) -> Vec<ActionDef> {
    let mut out = Vec::new();
    let trades = career.seat.trades();
    let seat_block = (!trades).then(|| "The manager or director of football decides this.".to_string());
    let remote = matches!(conv.method, comms::Method::Phone | comms::Method::KickChat);
    let remote_block = || Some("Too serious for a phone call or KickChat — meet face to face in the office or at the training ground.".to_string());
    if let Some(pid) = target_player(conv) {
        let Some(p) = world.player(pid) else { return out };
        let in_squad = p.club_id == Some(career.club_id);
        let ours = in_squad && p.loan.is_none();
        let is_club_rep = matches!(conv.kind, Kind::ClubRep { .. });
        let deal = career
            .market
            .deals
            .iter()
            .any(|d| d.player_id == pid && d.to == career.club_id && d.stage == market::Stage::PersonalTerms && d.kind != market::DealKind::Loan);
        if !is_club_rep && (ours || deal) {
            let open = career.talk.negotiations.iter().any(|n| n.player == pid && n.live());
            // Players expect serious contract talks face to face (agents during external deals can negotiate by phone).
            let phone_contract_block = if remote && matches!(conv.kind, Kind::Player { .. }) {
                Some("Formal contract talks with a player require a face-to-face meeting (or speak with his agent).".to_string())
            } else if conv.method == comms::Method::KickChat {
                Some("Contract negotiations cannot be conducted over KickChat — meet in person or call his agent.".to_string())
            } else {
                None
            };
            let block = seat_block
                .clone()
                .or(phone_contract_block)
                .or_else(|| if ours && !open { market::renewal_blocker(world, career, pid) } else { None });
            let label = if open {
                "Continue contract talks"
            } else if ours {
                "Discuss a new contract"
            } else {
                "Discuss personal terms"
            };
            out.push(def(Action::Negotiate, label, "Opens the contract negotiation. You can save a draft and decide later.", Some("contract"), block));
        }
        if !is_club_rep && in_squad && matches!(conv.kind, Kind::Player { .. }) {
            let block = if !career.seat.manager {
                Some("The manager decides time off.".to_string())
            } else if comms::on_leave(career, pid) {
                Some("He is already on leave.".to_string())
            } else {
                None
            };
            out.push(def(
                Action::GrantLeave { days: 3 },
                "Grant time off",
                "A few days away. He misses training and any games in that time.",
                Some("leave"),
                block,
            ));
            let train_block = if !career.seat.manager {
                Some("The manager runs training.".to_string())
            } else if remote {
                Some("Arrange extra training face to face at the training ground.".to_string())
            } else if career.players.get(&pid).is_some_and(|s| s.injury_days > 0) {
                Some("He is currently injured.".to_string())
            } else if comms::on_leave(career, pid) {
                Some("He is away on leave.".to_string())
            } else {
                None
            };
            out.push(def(
                Action::ExtraTraining,
                "Ask for extra training today",
                "Ask him to stay back after the session for extra drills (boosts sharpness and progress; adds slight fatigue).",
                None,
                train_block,
            ));
            out.push(def(
                Action::RequestKickfeedPost,
                "Ask to post on KickFeed",
                "Ask him to share a candid training photo with the supporters on KickFeed (depends on his trust and personality).",
                None,
                None,
            ));
        }
        if !is_club_rep && ours {
            let who = Who::Player(pid);
            let block = seat_block
                .clone()
                .or_else(|| if remote && matches!(conv.kind, Kind::Player { .. }) { remote_block() } else { None })
                .or_else(|| has_open(career, who, "A new contract").then(|| "You already promised that.".to_string()));
            out.push(def(
                Action::PromiseContract,
                "Promise a new contract",
                "You must open contract talks within 30 days or the promise is broken.",
                None,
                block,
            ));
            let block = seat_block
                .clone()
                .or_else(|| if remote && matches!(conv.kind, Kind::Player { .. }) { remote_block() } else { None })
                .or_else(|| has_open(career, who, "Not to sell").then(|| "You already promised that.".to_string()));
            out.push(def(Action::PromiseNoSale, "Promise not to sell him", "Broken if he leaves before the date.", None, block));
            if career.market.listed.contains(&pid) {
                let block = seat_block.clone().or_else(|| if remote { remote_block() } else { None });
                out.push(def(Action::RemoveFromList, "Take him off the transfer list", "He stays part of your plans.", None, block));
            } else {
                let block = seat_block.clone().or_else(|| if remote { remote_block() } else { None });
                out.push(def(
                    Action::TransferList,
                    "Put him on the transfer list",
                    "Other clubs are told he is available. He will not like it.",
                    None,
                    block,
                ));
            }
        } else if !deal && matches!(conv.kind, Kind::Agent { .. }) {
            let already_bid_promise = career.talk.comms.commitments.iter().any(|c| {
                c.status == comms::CommitStatus::Open && matches!(c.spec, Some(comms::PromiseSpec::MakeBid { player: x }) if x == pid)
            });
            let block = seat_block
                .clone()
                .or_else(|| already_bid_promise.then(|| "You already promised to submit a bid.".to_string()));
            out.push(def(
                Action::PromiseBid,
                format!("Promise to bid for {}", p.person.full_name()),
                "Commit to submitting a formal transfer bid within 14 days (builds trust; broken if you don't bid).",
                None,
                block,
            ));
        } else if !ours && !deal && matches!(conv.kind, Kind::ClubRep { .. }) {
            let already_bid_promise = career.talk.comms.commitments.iter().any(|c| {
                c.status == comms::CommitStatus::Open && matches!(c.spec, Some(comms::PromiseSpec::MakeBid { player: x }) if x == pid)
            });
            let block = seat_block
                .clone()
                .or_else(|| already_bid_promise.then(|| "You already promised to table an offer.".to_string()));
            out.push(def(
                Action::PromiseHoldOffer,
                "Ask for 72h & promise formal bid",
                "Commit to submitting a formal bid within 3 days (builds club-to-club goodwill and can soften their stance).",
                None,
                block,
            ));
        }
    }
    if remote && matches!(conv.kind, Kind::Staff { .. } | Kind::Player { .. } | Kind::Agent { .. } | Kind::Press { fixture: None }) {
        let can_invite_kind = match conv.kind {
            Kind::Staff { staff } => world.staff.iter().any(|s| s.id == staff && s.club_id == Some(career.club_id)),
            Kind::Player { player } => world.player(player).is_some_and(|p| p.club_id == Some(career.club_id)),
            Kind::Agent { .. } | Kind::Press { fixture: None } => matches!(conv.with, Who::Agent(_) | Who::Journalist(_)),
            _ => false,
        };
        if can_invite_kind {
            let block = super::whereabouts::can_summon(world, career, conv.with).err();
            let place_label = match super::whereabouts::manager_place(career) {
                crate::career::agenda::Place::TrainingGround => "Call to the training ground",
                crate::career::agenda::Place::Academy => "Call to the academy",
                crate::career::agenda::Place::Boardroom => "Call to the boardroom",
                crate::career::agenda::Place::Town => "Invite to meet in town",
                _ => "Call to my office",
            };
            out.push(def(
                Action::Summon,
                place_label,
                "Ask them to come meet you in person now (switches this call to face to face and brings them to your location).",
                None,
                block,
            ));
        }
    }
    if let Kind::Staff { staff } = conv.kind {
        let staff_obj = world.staff.iter().find(|s| s.id == staff);
        let own_staff = staff_obj.is_some_and(|s| s.club_id == Some(career.club_id));
        if own_staff {
            let who = Who::Staff(staff);
            let raise_block = (!career.seat.owner && !career.seat.director)
                .then(|| "The owner or director decides staff pay rises.".to_string())
                .or_else(|| if remote { remote_block() } else { None })
                .or_else(|| has_open(career, who, "An improved contract").then(|| "You already promised a pay rise.".to_string()));
            out.push(def(
                Action::PromiseStaffRaise,
                "Offer a pay rise",
                "Promise improved terms and a contract renewal (boosts trust and loyalty).",
                None,
                raise_block,
            ));
            let scout = staff_obj.is_some_and(|s| s.role == crate::model::StaffRole::Scout);
            for m in conv.mentions.iter().rev().take(4) {
                match m.kind {
                    MentionKind::Player if world.player(m.id).is_some_and(|p| p.club_id != Some(career.club_id)) => {
                        if !career.market.shortlist.contains(&m.id) {
                            out.push(def(
                                Action::ShortlistPlayer { player: m.id },
                                format!("Shortlist {}", m.label),
                                "Add this target to your transfer shortlist.",
                                None,
                                seat_block.clone(),
                            ));
                        }
                        if scout {
                            out.push(def(Action::ScoutPlayer { player: m.id }, format!("Scout {}", m.label), "A report on this player.", None, seat_block.clone()));
                        }
                    }
                    MentionKind::Club if scout && m.id != career.club_id => out.push(def(
                        Action::ScoutClub { club: m.id },
                        format!("Watch {} for two months", m.label),
                        "Reports on their squad.",
                        None,
                        seat_block.clone(),
                    )),
                    _ => {}
                }
            }
        }
    }
    out
}

/// What an action did.
#[derive(Debug, Clone, Serialize)]
pub struct Done {
    pub conversation: ConversationView,
    /// Contract talks opened, for the negotiation popup.
    pub negotiation: Option<u32>,
}

fn conv_of(career: &Career, conv_id: u32) -> Result<chat::Conversation, String> {
    let c = career.talk.conversations.iter().find(|c| c.id == conv_id).ok_or("no such conversation")?;
    if !c.open {
        return Err("That conversation has ended.".into());
    }
    Ok(c.clone())
}

fn log(career: &mut Career, conv_id: u32, kind: LogKind, said: &str, reply: &str, text: &str) {
    chat::note_in(career, conv_id, Some(said.to_string()), Some(reply.to_string()), Some(LogEntry { kind, text: text.to_string() }));
    if let Some(c) = career.talk.conversations.iter_mut().find(|c| c.id == conv_id) {
        c.patience = (c.patience - 1).max(1);
    }
}

#[allow(clippy::too_many_arguments)]
fn log_with_reaction(
    career: &mut Career,
    conv_id: u32,
    target: Who,
    kind: LogKind,
    said: &str,
    reply: &str,
    text: &str,
    mood_delta: i32,
    trust_delta: i32,
    respect_delta: i32,
    tension_delta: i32,
    reason: &str,
) {
    chat::note_in_with_reaction(
        career,
        conv_id,
        target,
        Some(said.to_string()),
        Some(reply.to_string()),
        Some(LogEntry { kind, text: text.to_string() }),
        mood_delta,
        trust_delta,
        respect_delta,
        tension_delta,
        Some(reason),
    );
    if tension_delta >= 0 {
        if let Some(c) = career.talk.conversations.iter_mut().find(|c| c.id == conv_id) {
            c.patience = (c.patience - 1).max(1);
        }
    }
}

/// Deferred commitment memory recorded once the NPC's reaction (AI or fallback)
/// is known so `Recent memories` reflects their true sentiment.
#[derive(Debug, Clone)]
pub struct CommitMemory {
    pub commit_id: u32,
    pub who: Who,
    pub kind: super::memory::Kind,
    pub text: String,
    pub importance: u8,
}

/// Deterministic fallback reply & capped deltas used only when AI is off,
/// `AI_DECIDES == 0`, the action is non-conversational (`Negotiate`/`Summon`),
/// or the LLM response fails/is unreadable.
#[derive(Debug, Clone)]
pub struct ActionFallback {
    pub reply: String,
    pub log_kind: LogKind,
    pub log_text: String,
    pub mood_delta: i32,
    pub rel_delta: i32,
    pub resp_delta: i32,
    pub tension_delta: i32,
    pub reason: Option<String>,
    pub mem_sentiment: i8,
    pub log_turn: bool,
}

/// Result of Phase 1 (`perform_mechanics`): hard deterministic game state has
/// been updated, while the NPC's conversational reply, tone, emotional deltas,
/// and memory sentiment are ready to be decided by the LLM (`AI_DECIDES = 1`)
/// or the hardened fallback.
#[derive(Debug, Clone)]
pub struct PreparedAction {
    pub conv_id: u32,
    pub action: Action,
    pub target: Who,
    pub user_line: String,
    pub action_brief: String,
    pub negotiation: Option<u32>,
    pub use_ai: bool,
    pub extra_logs: Vec<LogEntry>,
    pub commit_mem: Option<CommitMemory>,
    pub fallback: ActionFallback,
}

fn scaled(v: i32, fit: f32) -> i32 {
    (v as f32 * fit).round() as i32
}

fn is_preseason(career: &Career) -> bool {
    let any_comp = career.season.fixtures.iter().any(|f| {
        f.result.is_some()
            && f.kind != crate::career::FixtureKind::Friendly
            && (f.home == career.club_id || f.away == career.club_id)
    });
    !any_comp && matches!(career.date.month, 6..=8)
}

fn record_commit_memory(career: &mut Career, cm: &CommitMemory, sentiment: i8) {
    super::memory::remember_with_source(
        career,
        cm.who,
        cm.kind,
        &[Who::User],
        &cm.text,
        sentiment,
        cm.importance,
        Some(format!("commit:{}", cm.commit_id)),
    );
}

/// Phase 1 of sidebar actions: validates eligibility and executes ONLY the hard
/// deterministic game-state mutations (leave dates, transfer listing, scouting,
/// training drill work, commitments) without applying hardcoded emotional boosts
/// or canned replies.
pub fn perform_mechanics(world: &World, career: &mut Career, conv_id: u32, action: Action) -> Result<PreparedAction, String> {
    let raw_conv = conv_of(career, conv_id)?;
    let conv = if let Some(r) = &raw_conv.room {
        let focus_who = r.pinned.or(r.last_speaker).unwrap_or(r.lead);
        let idx = r.members.iter().position(|m| m.who == focus_who && !m.left);
        let mut target = chat::seated(&raw_conv, idx);
        if matches!(target.kind, Kind::Team) {
            if let Who::Player(pid) = target.with {
                target.kind = Kind::Player { player: pid };
            }
        }
        target
    } else {
        raw_conv
    };
    let defs = available(world, career, &conv);
    let d = defs
        .iter()
        .find(|d| std::mem::discriminant(&d.action) == std::mem::discriminant(&action))
        .ok_or("That cannot be done in this conversation.")?;
    if !d.enabled {
        return Err(d.why_not.clone().unwrap_or_else(|| "Not possible right now.".into()));
    }
    let who = conv.with;
    let today = career.date;
    let in_room = conv.room.is_some();
    let target_first = conv.with_name.split_whitespace().next().unwrap_or("").to_string();
    let address_prefix = |line: &str| -> String {
        if in_room && !target_first.is_empty() {
            let mut chars = line.chars();
            match chars.next() {
                Some(first_ch) => format!("{target_first}, {}{}", first_ch.to_lowercase(), chars.as_str()),
                None => line.to_string(),
            }
        } else {
            line.to_string()
        }
    };

    let morale_cap = super::verdict::MORALE_TURN();
    let rel_cap = super::verdict::RELATIONSHIP_TURN();
    let resp_cap = super::verdict::RESPECT_TURN();

    let mut negotiation = None;
    let mut extra_logs: Vec<LogEntry> = Vec::new();
    let mut commit_mem: Option<CommitMemory> = None;
    let mut use_ai = true;
    let user_line: String;
    let action_brief: String;
    let fallback: ActionFallback;

    match action {
        Action::Negotiate => {
            use_ai = false;
            let pid = target_player(&conv).ok_or("no player")?;
            let id = negotiate::open(world, career, pid, Some(conv_id))?;
            negotiation = Some(id);
            let n = career.talk.negotiations.iter().find(|n| n.id == id).cloned().ok_or("no negotiation")?;
            if let Some(c) = career.talk.conversations.iter_mut().find(|c| c.id == conv_id) {
                c.negotiation = Some(id);
            }
            user_line = "Let's talk about a contract.".into();
            action_brief = String::new();
            fallback = ActionFallback {
                reply: format!("Alright, let's talk numbers. We're looking for {}.", n.ask.summary()),
                log_kind: LogKind::Action,
                log_text: format!("Contract talks opened for {}", n.player_name),
                mood_delta: 0,
                rel_delta: 0,
                resp_delta: 0,
                tension_delta: 0,
                reason: None,
                mem_sentiment: 0,
                log_turn: n.rounds.is_empty(),
            };
        }
        Action::GrantLeave { days } => {
            let Some(pid) = target_player(&conv) else { return Err("no player".into()) };
            let p = world.player(pid).ok_or("no player")?;
            let days = days.clamp(1, 14);
            let back = today.add_days(i64::from(days));
            let jaded_before = crate::career::training::player_jaded(career, pid);
            let freshness = crate::career::training::Freshness::of(jaded_before);
            let cond = career.players.get(&pid).map(|s| s.condition).unwrap_or(1.0);
            let cond_pct = (cond * 100.0).round() as u32;
            let preseason = is_preseason(career);

            // Hard deterministic leave mechanics.
            career.talk.comms.leave.insert(pid, back);
            if let Some(tp) = career.training.players.get_mut(&pid) {
                tp.jaded = (tp.jaded - 0.18).max(0.0);
            }
            let missed: Vec<(String, String)> = career
                .season
                .fixtures
                .iter()
                .filter(|f| (f.home == career.club_id || f.away == career.club_id) && f.result.is_none() && f.date >= today && f.date < back)
                .map(|f| {
                    let opp_id = if f.home == career.club_id { f.away } else { f.home };
                    let opp = world.club(opp_id).map(|c| c.name.clone()).unwrap_or_else(|| "the next opponent".into());
                    (super::day_text(f.date), opp)
                })
                .collect();
            let back_str = super::day_text(back);
            let text = format!("Time off until {back_str}");
            let commit_id = comms::commit_with_options(
                world,
                career,
                who,
                CommitKind::Action,
                text.clone(),
                Some(back),
                Some(conv_id),
                None,
                Some(super::memory::Kind::Leave),
                None,
                false,
            );
            commit_mem = Some(CommitMemory {
                commit_id,
                who,
                kind: super::memory::Kind::Leave,
                text: format!("you said: {}", text.to_lowercase()),
                importance: 5,
            });
            if !missed.is_empty() {
                let dates: Vec<&str> = missed.iter().map(|(d, _)| d.as_str()).collect();
                extra_logs.push(LogEntry {
                    kind: LogKind::Warning,
                    text: format!("He will miss the game on {}.", dates.join(", ")),
                });
            }

            user_line = address_prefix(&format!("Take {days} days off. Clear your head."));

            // Build rich factual context for AI_DECIDES.
            let fixture_note = if !missed.is_empty() {
                let list: Vec<String> = missed.iter().map(|(d, opp)| format!("{opp} on {d}")).collect();
                format!("YOU WILL MISS: {}", list.join(", "))
            } else if let Some(nf) = super::today_fixture(career).or_else(|| career.next_fixture()) {
                let opp_id = if nf.home == career.club_id { nf.away } else { nf.home };
                let opp = world.club(opp_id).map(|c| c.name.as_str()).unwrap_or("the next opponent");
                format!("you return on {back_str} in time for {opp} on {}", super::day_text(nf.date))
            } else {
                format!("you return on {back_str}")
            };
            let phase_note = if preseason {
                "pre-season (the squad only just returned from summer holiday)"
            } else {
                "mid-season"
            };
            let after_row = conv.tension >= 2 || conv.mood_moved < 0;
            let conv_note = if conv.subject == Subject::Leave {
                "you asked for time off in this meeting"
            } else if after_row {
                "the manager JUST criticised or argued with you moments ago in this conversation — sending you home right after a row feels like being sidelined or told to cool off, NOT a reward"
            } else {
                "you did NOT ask for time off"
            };
            action_brief = format!(
                "[SIDEBAR ACTION EXECUTED BY MANAGER]: The manager just ordered you onto {days} days of time off (returning {back_str}; {fixture_note}). Context: today is {} ({phase_note}); your fitness is {cond_pct}% and freshness is {freshness:?}; {conv_note}. The leave is ALREADY registered in the system — do NOT output grant_leave in changes. React honestly according to your traits, fitness, and whether you actually wanted time off or will miss a match, and set realistic morale/relationship/respect deltas in changes.",
                super::day_text(today),
            );

            // Hardened AI-off / timeout fallback scaled by real fatigue, timing, conflict & ambition.
            let needs_rest = conv.subject == Subject::Leave
                || matches!(freshness, crate::career::training::Freshness::Jaded | crate::career::training::Freshness::Tiring)
                || cond < 0.78;
            let ambitious = p.hidden.personality.ambition >= 65 || p.hidden.personality.professionalism >= 70 || p.loan.is_some();
            let misses_match = !missed.is_empty();

            let (m, rel_d, tension_d, reply_txt, mem_sent) = if needs_rest {
                let base_m = if matches!(freshness, crate::career::training::Freshness::Jaded) || conv.subject == Subject::Leave {
                    5
                } else {
                    3
                };
                (
                    scaled(base_m, conv.fit).clamp(-morale_cap, morale_cap),
                    scaled(2, conv.fit).clamp(-rel_cap, rel_cap),
                    -2,
                    "Thank you, boss. My legs really needed a breather.",
                    1,
                )
            } else if after_row {
                if ambitious || misses_match {
                    (
                        -1,
                        0,
                        0,
                        "Sending me home right after that? Fine, I'll take the days, but I'd rather be on the grass proving you wrong.",
                        -1,
                    )
                } else {
                    (0, 0, -1, "Alright, boss. I'll take the few days and clear my head.", 0)
                }
            } else if misses_match && ambitious {
                (
                    -1,
                    0,
                    1,
                    "I'm fit and sharp, boss — I don't want to miss a match when I'm ready to play.",
                    -1,
                )
            } else if ambitious || misses_match || preseason {
                (
                    0,
                    0,
                    0,
                    "I've only just got back into training and feel sharp, boss — but if you want me to take a few days, I'll see you back on the grass.",
                    0,
                )
            } else {
                (
                    scaled(2, conv.fit).clamp(-morale_cap, morale_cap),
                    1.min(rel_cap),
                    -1,
                    "Cheers, boss. I'll recharge and come back sharp.",
                    1,
                )
            };

            fallback = ActionFallback {
                reply: reply_txt.into(),
                log_kind: LogKind::Action,
                log_text: text,
                mood_delta: m,
                rel_delta: rel_d,
                resp_delta: 0,
                tension_delta: tension_d,
                reason: Some("Granted time off".into()),
                mem_sentiment: mem_sent,
                log_turn: true,
            };
        }
        Action::PromiseContract => {
            let pid = target_player(&conv).ok_or("no player")?;
            let due = today.add_days(30);
            let text = "A new contract offer within 30 days".to_string();
            let commit_id = comms::commit_with_options(
                world,
                career,
                Who::Player(pid),
                CommitKind::Promise,
                text.clone(),
                Some(due),
                Some(conv_id),
                None,
                Some(super::memory::Kind::Promise),
                None,
                false,
            );
            commit_mem = Some(CommitMemory {
                commit_id,
                who: Who::Player(pid),
                kind: super::memory::Kind::Promise,
                text: format!("you said: {}", text.to_lowercase()),
                importance: 8,
            });
            user_line = address_prefix("We'll put a new contract in front of you within a month.");
            action_brief = format!(
                "[SIDEBAR ACTION EXECUTED BY MANAGER]: The manager formally promised you a new contract offer within 30 days (by {}). This promise is ALREADY logged — do NOT emit promise in changes. React in character and set realistic morale/relationship/respect deltas.",
                super::day_text(due),
            );
            fallback = ActionFallback {
                reply: "Good. I'll hold you to that.".into(),
                log_kind: LogKind::Promise,
                log_text: format!("{text} (by {})", super::day_text(due)),
                mood_delta: scaled(4, conv.fit).clamp(-morale_cap, morale_cap),
                rel_delta: scaled(2, conv.fit).clamp(-rel_cap, rel_cap),
                resp_delta: 0,
                tension_delta: -2,
                reason: Some("Promised contract talks".into()),
                mem_sentiment: 2,
                log_turn: true,
            };
        }
        Action::PromiseNoSale => {
            let pid = target_player(&conv).ok_or("no player")?;
            let due = market::window_closes(today).unwrap_or_else(|| today.add_days(120)).max(today.add_days(30));
            let text = format!("Not to sell him before {}", super::day_text(due));
            let commit_id = comms::commit_with_options(
                world,
                career,
                Who::Player(pid),
                CommitKind::Promise,
                text.clone(),
                Some(due),
                Some(conv_id),
                None,
                Some(super::memory::Kind::Promise),
                None,
                false,
            );
            commit_mem = Some(CommitMemory {
                commit_id,
                who: Who::Player(pid),
                kind: super::memory::Kind::Promise,
                text: format!("you said: {}", text.to_lowercase()),
                importance: 8,
            });
            user_line = address_prefix("He's not for sale. You have my word.");
            action_brief = format!(
                "[SIDEBAR ACTION EXECUTED BY MANAGER]: The manager formally promised not to sell you before {}. This promise is ALREADY logged — do NOT emit promise in changes. React honestly (remember whether you actually want to stay or leave) and set realistic deltas.",
                super::day_text(due),
            );
            fallback = ActionFallback {
                reply: "That's good to hear.".into(),
                log_kind: LogKind::Promise,
                log_text: text,
                mood_delta: scaled(3, conv.fit).clamp(-morale_cap, morale_cap),
                rel_delta: scaled(2, conv.fit).clamp(-rel_cap, rel_cap),
                resp_delta: 0,
                tension_delta: -2,
                reason: Some("Backed to stay at club".into()),
                mem_sentiment: 2,
                log_turn: true,
            };
        }
        Action::TransferList | Action::RemoveFromList => {
            let pid = target_player(&conv).ok_or("no player")?;
            let list = action == Action::TransferList;
            market::set_listing(world, career, pid, list, false)?;
            let (said, reply, text, reason, m, td, sent, brief) = if list {
                (
                    "We're going to listen to offers for you.",
                    "So that's it, then. Fine.",
                    "Put on the transfer list",
                    "Put on transfer list",
                    (-morale_cap).max(-6),
                    2,
                    -2,
                    "[SIDEBAR ACTION EXECUTED BY MANAGER]: The manager just put you on the transfer list. React honestly in character and set realistic morale/relationship/respect deltas.",
                )
            } else {
                (
                    "You're off the list. You're part of our plans.",
                    "Right. Good. Thanks.",
                    "Taken off the transfer list",
                    "Taken off transfer list",
                    5.min(morale_cap),
                    -2,
                    1,
                    "[SIDEBAR ACTION EXECUTED BY MANAGER]: The manager just removed you from the transfer list and told you you're part of the plans. React honestly in character and set realistic deltas.",
                )
            };
            user_line = address_prefix(said);
            action_brief = brief.into();
            fallback = ActionFallback {
                reply: reply.into(),
                log_kind: LogKind::Action,
                log_text: text.into(),
                mood_delta: m,
                rel_delta: 0,
                resp_delta: 0,
                tension_delta: td,
                reason: Some(reason.into()),
                mem_sentiment: sent,
                log_turn: true,
            };
        }
        Action::ScoutPlayer { player } => {
            let ready = market::scout(world, career, player)?;
            let pname = world.player(player).map(|p| p.person.full_name()).unwrap_or_default();
            let text = format!("Scouting {pname}: a report is due on {}", super::day_text(ready));
            let commit_id = comms::commit_with_options(
                world,
                career,
                who,
                CommitKind::Action,
                text.clone(),
                Some(ready),
                Some(conv_id),
                None,
                None,
                None,
                false,
            );
            commit_mem = Some(CommitMemory {
                commit_id,
                who,
                kind: super::memory::Kind::Talk,
                text: format!("you said: {}", text.to_lowercase()),
                importance: 3,
            });
            user_line = address_prefix(&format!("Go and watch {pname} for me."));
            action_brief = format!(
                "[SIDEBAR ACTION EXECUTED BY MANAGER]: The manager just assigned you to scout {pname} (report due {}). The scouting assignment is ALREADY booked — do NOT emit action in changes. Acknowledge in character.",
                super::day_text(ready),
            );
            fallback = ActionFallback {
                reply: "Will do. I'll report back.".into(),
                log_kind: LogKind::Action,
                log_text: text,
                mood_delta: 0,
                rel_delta: 0,
                resp_delta: 0,
                tension_delta: 0,
                reason: None,
                mem_sentiment: 0,
                log_turn: true,
            };
        }
        Action::ScoutClub { club } => {
            let Kind::Staff { staff } = conv.kind else { return Err("Only a scout can do that.".into()) };
            let brief = crate::career::recruit::Brief {
                position: None,
                min_age: None,
                max_age: None,
                max_value: None,
                max_wage: None,
                target: Default::default(),
            };
            crate::career::recruit::assign(world, career, staff, crate::career::recruit::Focus::Club { id: club }, brief, Some(2))?;
            let cname = world.club(club).map(|c| c.name.clone()).unwrap_or_default();
            let text = format!("Watching {cname} for two months");
            let commit_id = comms::commit_with_options(
                world,
                career,
                who,
                CommitKind::Action,
                text.clone(),
                Some(today.add_days(60)),
                Some(conv_id),
                None,
                None,
                None,
                false,
            );
            commit_mem = Some(CommitMemory {
                commit_id,
                who,
                kind: super::memory::Kind::Talk,
                text: format!("you said: {}", text.to_lowercase()),
                importance: 3,
            });
            user_line = address_prefix(&format!("Spend some time at {cname}."));
            action_brief = format!(
                "[SIDEBAR ACTION EXECUTED BY MANAGER]: The manager just assigned you to scout {cname} for two months. The assignment is ALREADY booked — do NOT emit action in changes. Acknowledge in character."
            );
            fallback = ActionFallback {
                reply: "On it. I'll file reports as I go.".into(),
                log_kind: LogKind::Action,
                log_text: text,
                mood_delta: 0,
                rel_delta: 0,
                resp_delta: 0,
                tension_delta: 0,
                reason: None,
                mem_sentiment: 0,
                log_turn: true,
            };
        }
        Action::ExtraTraining => {
            let pid = target_player(&conv).ok_or("no player")?;
            let p = world.player(pid).ok_or("no player")?;
            let rel = relations::get(world, career, who, Who::User);
            let pt = career.training.players.entry(pid).or_default();
            let tired = pt.jaded > 0.68;
            let willing = !tired && (p.hidden.personality.professionalism >= 50 || rel.trust >= 0);
            user_line = address_prefix("Stay back after training today — I want some extra work on the grass.");
            if willing {
                let n = crate::model::Attributes::NAMES.len();
                if pt.progress.len() < n {
                    pt.progress.resize(n, 0.0);
                }
                if pt.work.len() < n {
                    pt.work.resize(n, 0.0);
                }
                pt.sharpness = (pt.sharpness + 0.055).min(1.0);
                pt.acute += 0.12;
                pt.jaded = (pt.jaded + 0.025).min(1.0);
                for a in ["first_touch", "passing", "finishing", "stamina"] {
                    if let Some(idx) = crate::model::Attributes::NAMES.iter().position(|x| *x == a) {
                        pt.progress[idx] += 0.07;
                        pt.work[idx] += 0.07;
                    }
                }
                action_brief = "[SIDEBAR ACTION EXECUTED BY MANAGER]: The manager asked you to stay back for extra training today and you agreed to do the session (already logged — do NOT emit extra_training in changes). React in character and set realistic deltas.".into();
                fallback = ActionFallback {
                    reply: "No problem, boss. I'll grab a bag of balls and stay out an extra hour.".into(),
                    log_kind: LogKind::Action,
                    log_text: "Stayed back for extra training today (+sharpness & drill progress)".into(),
                    mood_delta: 0,
                    rel_delta: 1,
                    resp_delta: 1,
                    tension_delta: -1,
                    reason: Some("Accepted extra training".into()),
                    mem_sentiment: 1,
                    log_turn: true,
                };
            } else {
                let reply = if tired {
                    "Gaffer, my legs are completely gone already. I need recovery, not another session."
                } else {
                    "I've already put a full shift in today, boss. I'm heading in."
                };
                let why = if tired { "your legs are heavy/jaded and you need recovery" } else { "you feel you've already done enough today" };
                action_brief = format!(
                    "[SIDEBAR ACTION EXECUTED BY MANAGER]: The manager asked you to stay back for extra training today and you DECLINED because {why} (already logged — do NOT emit extra_training in changes). Push back in character and set realistic deltas."
                );
                fallback = ActionFallback {
                    reply: reply.into(),
                    log_kind: LogKind::Warning,
                    log_text: "Declined extra training today".into(),
                    mood_delta: -2,
                    rel_delta: 0,
                    resp_delta: 0,
                    tension_delta: 1,
                    reason: Some("Declined extra training".into()),
                    mem_sentiment: -1,
                    log_turn: true,
                };
            }
        }
        Action::RequestKickfeedPost => {
            let pid = target_player(&conv).ok_or("no player")?;
            let p = world.player(pid).ok_or("no player")?;
            let rel = relations::get(world, career, who, Who::User);
            let willing = rel.trust >= -10 && (p.hidden.personality.controversy >= 60 || p.hidden.personality.professionalism >= 65 || rel.trust >= 15);
            user_line = address_prefix("Put something up on KickFeed for the supporters today — give them a lift.");
            if willing {
                use crate::career::kickfeed::{self, Author, Draft, PostKind, Tone};
                let cname = world.club(career.club_id).map(|c| c.name.as_str()).unwrap_or("the club");
                let caption = format!("Putting in the extra shift on the grass today for {cname}. Ready for the next one! ⚽🔥");
                let scene = format!("candid photo of {} smiling in training kit on the pitch after an extra session", p.person.full_name());
                let d = Draft::new(Author::Player(pid), PostKind::Social, Tone::Happy, caption.clone(), 3)
                    .topic("manager request")
                    .photo(Author::Player(pid), "portrait", scene);
                kickfeed::publish(world, career, d);
                action_brief = "[SIDEBAR ACTION EXECUTED BY MANAGER]: The manager asked you to post on KickFeed for the supporters and you agreed and posted it (already published — do NOT emit kickfeed_post in changes). React in character.".into();
                fallback = ActionFallback {
                    reply: "Yeah, sure thing boss! I'll snap a quick photo after training and post it now.".into(),
                    log_kind: LogKind::Action,
                    log_text: format!("Posted a photo on KickFeed: \"{caption}\""),
                    mood_delta: 0,
                    rel_delta: 1,
                    resp_delta: 0,
                    tension_delta: -1,
                    reason: Some("Backed supporter post".into()),
                    mem_sentiment: 1,
                    log_turn: true,
                };
            } else {
                action_brief = "[SIDEBAR ACTION EXECUTED BY MANAGER]: The manager asked you to post on KickFeed for the supporters and you DECLINED — you want to keep your head down off social media right now (do NOT emit kickfeed_post in changes). React in character.".into();
                fallback = ActionFallback {
                    reply: "I'd rather keep my head down and stay off KickFeed right now, boss.".into(),
                    log_kind: LogKind::Info,
                    log_text: "Declined to post on KickFeed".into(),
                    mood_delta: 0,
                    rel_delta: 0,
                    resp_delta: 0,
                    tension_delta: 0,
                    reason: None,
                    mem_sentiment: 0,
                    log_turn: true,
                };
            }
        }
        Action::ShortlistPlayer { player } => {
            if !career.market.shortlist.contains(&player) {
                career.market.shortlist.push(player);
            }
            let pname = world.player(player).map(|p| p.person.full_name()).unwrap_or_default();
            let text = format!("Added {pname} to the transfer shortlist");
            let commit_id = comms::commit_with_options(
                world,
                career,
                who,
                CommitKind::Action,
                text.clone(),
                None,
                Some(conv_id),
                None,
                None,
                None,
                false,
            );
            commit_mem = Some(CommitMemory {
                commit_id,
                who,
                kind: super::memory::Kind::Talk,
                text: format!("you said: {}", text.to_lowercase()),
                importance: 3,
            });
            user_line = address_prefix(&format!("Let's put {pname} on our transfer shortlist."));
            action_brief = format!(
                "[SIDEBAR ACTION EXECUTED BY MANAGER]: The manager just added {pname} to the club's transfer shortlist (already saved — do NOT emit action in changes). React honestly in character (including whether the player is realistic for our club)."
            );
            fallback = ActionFallback {
                reply: "Done — I'll keep a close eye on him.".into(),
                log_kind: LogKind::Action,
                log_text: text,
                mood_delta: 0,
                rel_delta: 0,
                resp_delta: 0,
                tension_delta: 0,
                reason: None,
                mem_sentiment: 0,
                log_turn: true,
            };
        }
        Action::PromiseStaffRaise => {
            let text = "An improved contract and pay rise".to_string();
            let due = today.add_days(30);
            let commit_id = comms::commit_with_options(
                world,
                career,
                who,
                CommitKind::Promise,
                text.clone(),
                Some(due),
                Some(conv_id),
                None,
                Some(super::memory::Kind::Promise),
                None,
                false,
            );
            commit_mem = Some(CommitMemory {
                commit_id,
                who,
                kind: super::memory::Kind::Promise,
                text: format!("you said: {}", text.to_lowercase()),
                importance: 8,
            });
            user_line = address_prefix("You've earned a pay rise. We'll draw up improved terms for you.");
            action_brief = format!(
                "[SIDEBAR ACTION EXECUTED BY MANAGER]: The manager formally promised you an improved contract and pay rise within 30 days (by {}). This promise is ALREADY logged — do NOT emit promise in changes and do NOT invent any £ wage numbers. React warmly in character and set realistic relationship/respect deltas.",
                super::day_text(due),
            );
            fallback = ActionFallback {
                reply: "That means a lot — thank you. Send the paperwork over when it's ready.".into(),
                log_kind: LogKind::Promise,
                log_text: format!("Promised: {text}"),
                mood_delta: 0,
                rel_delta: scaled(4, conv.fit).clamp(-rel_cap, rel_cap),
                resp_delta: scaled(3, conv.fit).clamp(-resp_cap, resp_cap),
                tension_delta: -2,
                reason: Some("Promised pay rise".into()),
                mem_sentiment: 2,
                log_turn: true,
            };
        }
        Action::PromiseBid => {
            let pid = target_player(&conv).ok_or("no player")?;
            let pname = world.player(pid).map(|p| p.person.full_name()).unwrap_or_else(|| "the player".into());
            let due = today.add_days(14);
            let text = format!("Submit a transfer bid for {pname} within 14 days");
            let commit_id = comms::commit_with_options(
                world,
                career,
                who,
                CommitKind::Promise,
                text.clone(),
                Some(due),
                Some(conv_id),
                Some(comms::PromiseSpec::MakeBid { player: pid }),
                Some(super::memory::Kind::Promise),
                None,
                false,
            );
            commit_mem = Some(CommitMemory {
                commit_id,
                who,
                kind: super::memory::Kind::Promise,
                text: format!("you said: {}", text.to_lowercase()),
                importance: 8,
            });
            user_line = address_prefix(&format!("We're serious about {pname} — I'll submit a formal transfer bid within two weeks."));
            action_brief = format!(
                "[SIDEBAR ACTION EXECUTED BY MANAGER]: The manager formally promised to submit a transfer bid for {pname} within 14 days (by {}). This promise is ALREADY logged — do NOT emit promise in changes. React in character.",
                super::day_text(due),
            );
            fallback = ActionFallback {
                reply: "Good to hear. Put the bid in to his club and we'll be ready to talk terms.".into(),
                log_kind: LogKind::Promise,
                log_text: text,
                mood_delta: 0,
                rel_delta: scaled(3, conv.fit).clamp(-rel_cap, rel_cap),
                resp_delta: scaled(2, conv.fit).clamp(-resp_cap, resp_cap),
                tension_delta: -1,
                reason: Some("Committed to formal bid".into()),
                mem_sentiment: 1,
                log_turn: true,
            };
        }
        Action::PromiseHoldOffer => {
            let pid = target_player(&conv).ok_or("no player")?;
            let pname = world.player(pid).map(|p| p.person.full_name()).unwrap_or_else(|| "the player".into());
            let due = today.add_days(3);
            let text = format!("Submit a formal transfer offer for {pname} within 3 days");
            let commit_id = comms::commit_with_options(
                world,
                career,
                who,
                CommitKind::Promise,
                text.clone(),
                Some(due),
                Some(conv_id),
                Some(comms::PromiseSpec::MakeBid { player: pid }),
                Some(super::memory::Kind::Promise),
                None,
                false,
            );
            commit_mem = Some(CommitMemory {
                commit_id,
                who,
                kind: super::memory::Kind::Promise,
                text: format!("you said: {}", text.to_lowercase()),
                importance: 8,
            });
            let shifted = career.talk.shift_fee_adj(pid, -2);
            let reply = if shifted < 0 {
                format!("Fair enough — we'll give you 72 hours to table a formal bid for {pname}, and we can show a little flexibility if the structure is clean.")
            } else {
                format!("Understood — you have 72 hours to put a formal offer on the table for {pname}.")
            };
            user_line = address_prefix(&format!("Give us 72 hours — we'll put a formal offer on the table for {pname}."));
            action_brief = format!(
                "[SIDEBAR ACTION EXECUTED BY MANAGER]: The manager committed to submit a formal transfer offer for {pname} within 72 hours (by {}). This commitment is ALREADY logged — do NOT emit promise in changes. React in character.",
                super::day_text(due),
            );
            fallback = ActionFallback {
                reply,
                log_kind: LogKind::Promise,
                log_text: text,
                mood_delta: 0,
                rel_delta: scaled(3, conv.fit).clamp(-rel_cap, rel_cap),
                resp_delta: scaled(2, conv.fit).clamp(-resp_cap, resp_cap),
                tension_delta: -1,
                reason: Some("Promised 72h offer".into()),
                mem_sentiment: 1,
                log_turn: true,
            };
        }
        Action::Summon => {
            use_ai = false;
            let dest = super::whereabouts::manager_place(career);
            let conv_idx = career.talk.conversations.iter().position(|c| c.id == conv_id).ok_or("no such conversation")?;
            let msg = chat::summon_in_conv(world, career, conv_idx, who, dest);
            let prompt_line = match dest {
                crate::career::agenda::Place::TrainingGround => "Come over to the training ground — let's talk face to face.",
                crate::career::agenda::Place::Academy => "Come over to the academy — let's talk face to face.",
                crate::career::agenda::Place::Boardroom => "Come up to the boardroom — let's talk face to face.",
                crate::career::agenda::Place::Town => "Let's meet in town — much easier to talk face to face.",
                _ => "Come over to my office — let's talk face to face.",
            };
            let reply_line = if matches!(who, Who::Agent(_) | Who::Journalist(_)) {
                "Sounds good. Give me ten minutes and I'll be there."
            } else {
                "On my way, boss. Give me a couple of minutes."
            };
            user_line = prompt_line.into();
            action_brief = String::new();
            fallback = ActionFallback {
                reply: reply_line.into(),
                log_kind: LogKind::Action,
                log_text: msg,
                mood_delta: 0,
                rel_delta: 0,
                resp_delta: 0,
                tension_delta: 0,
                reason: None,
                mem_sentiment: 0,
                log_turn: true,
            };
        }
    }

    Ok(PreparedAction {
        conv_id,
        action,
        target: who,
        user_line,
        action_brief,
        negotiation,
        use_ai,
        extra_logs,
        commit_mem,
        fallback,
    })
}

/// Builds the LLM prompt for a prepared sidebar action when `AI_DECIDES = 1`.
pub fn prepare_ai_reaction(
    world: &World,
    career: &Career,
    prepared: &PreparedAction,
    budget: Option<u32>,
) -> Result<chat::Plan, String> {
    prepare_ai_reaction_with_options(world, career, prepared, budget, None)
}

/// Like [`prepare_ai_reaction`], also forwarding `history_turns`.
pub fn prepare_ai_reaction_with_options(
    world: &World,
    career: &Career,
    prepared: &PreparedAction,
    budget: Option<u32>,
    history_turns: Option<u32>,
) -> Result<chat::Plan, String> {
    chat::prepare_ai_action_plan(
        world,
        career,
        prepared.conv_id,
        prepared.target,
        &prepared.user_line,
        &prepared.action_brief,
        &prepared.fallback.reply,
        budget,
        history_turns,
    )
}

/// Phase 2A: Applies the LLM's reply & capped verdict for a prepared sidebar
/// action (`AI_DECIDES = 1`), records its log entries, and writes the deferred
/// commitment memory with the NPC's true reaction sentiment.
/// Falls back cleanly to [`apply_fallback`] if `ai_reply` is `None`.
pub fn apply_ai_reaction(
    world: &World,
    career: &mut Career,
    prepared: &PreparedAction,
    ai_reply: Option<chat::NpcReply>,
) -> Result<Done, String> {
    let Some(reply) = ai_reply else {
        return apply_fallback(world, career, prepared);
    };
    let _ = chat::apply_ai_action_reply(world, career, prepared.conv_id, prepared.target, &prepared.user_line, reply)?;

    let mut mem_sentiment: i8 = 0;
    if let Some(c) = career.talk.conversations.iter_mut().find(|c| c.id == prepared.conv_id) {
        if let Some(last_npc) = c
            .turns
            .iter_mut()
            .rev()
            .find(|t| !t.user && t.tone.as_deref() != Some("room") && t.tone.as_deref() != Some("aside"))
        {
            let net_delta: i32 = last_npc.deltas.iter().map(|(_, v)| *v).sum();
            mem_sentiment = chat::sentiment_from_reaction(net_delta, last_npc.tone.as_deref());
            if last_npc.note.is_none() && !prepared.fallback.log_text.is_empty() {
                last_npc.note = Some(prepared.fallback.log_text.clone());
            }
        }
        if !prepared.fallback.log_text.is_empty() {
            c.log.push(LogEntry {
                kind: prepared.fallback.log_kind,
                text: prepared.fallback.log_text.clone(),
            });
        }
        for entry in &prepared.extra_logs {
            c.log.push(entry.clone());
        }
    }
    if let Some(cm) = &prepared.commit_mem {
        record_commit_memory(career, cm, mem_sentiment);
    }
    let c = career.talk.conversations.iter().find(|c| c.id == prepared.conv_id).cloned().ok_or("no such conversation")?;
    Ok(Done {
        conversation: chat::view(world, career, &c),
        negotiation: prepared.negotiation,
    })
}

/// Phase 2B: Applies the hardened deterministic fallback (AI off, `AI_DECIDES == 0`,
/// non-conversational action, or LLM failure).
pub fn apply_fallback(world: &World, career: &mut Career, prepared: &PreparedAction) -> Result<Done, String> {
    let fb = &prepared.fallback;
    if fb.mood_delta != 0 {
        if let Who::Player(pid) = prepared.target {
            career.talk.shift_mood(pid, fb.mood_delta);
        }
    }
    if fb.rel_delta != 0 || fb.resp_delta != 0 {
        relations::adjust(career, prepared.target, Who::User, fb.rel_delta, fb.resp_delta, 0);
    }
    if fb.log_turn {
        if let Some(reason) = fb.reason.as_deref() {
            log_with_reaction(
                career,
                prepared.conv_id,
                prepared.target,
                fb.log_kind,
                &prepared.user_line,
                &fb.reply,
                &fb.log_text,
                fb.mood_delta,
                fb.rel_delta,
                fb.resp_delta,
                fb.tension_delta,
                reason,
            );
        } else {
            log(career, prepared.conv_id, fb.log_kind, &prepared.user_line, &fb.reply, &fb.log_text);
        }
    }
    for entry in &prepared.extra_logs {
        chat::note_in(career, prepared.conv_id, None, None, Some(entry.clone()));
    }
    if let Some(cm) = &prepared.commit_mem {
        record_commit_memory(career, cm, fb.mem_sentiment);
    }
    let c = career.talk.conversations.iter().find(|c| c.id == prepared.conv_id).cloned().ok_or("no such conversation")?;
    Ok(Done {
        conversation: chat::view(world, career, &c),
        negotiation: prepared.negotiation,
    })
}

/// Does an action from a conversation (1-on-1 or inside a meeting room, C1.9)
/// using deterministic fallback reactions (AI-off / unit-test entry point).
pub fn perform(world: &World, career: &mut Career, conv_id: u32, action: Action) -> Result<Done, String> {
    let prepared = perform_mechanics(world, career, conv_id, action)?;
    apply_fallback(world, career, &prepared)
}
