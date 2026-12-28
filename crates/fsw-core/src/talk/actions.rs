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

fn scaled(v: i32, fit: f32) -> i32 {
    (v as f32 * fit).round() as i32
}

/// Does an action from a conversation (1-on-1 or inside a meeting room, C1.9).
pub fn perform(world: &World, career: &mut Career, conv_id: u32, action: Action) -> Result<Done, String> {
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
    let d = defs.iter().find(|d| std::mem::discriminant(&d.action) == std::mem::discriminant(&action)).ok_or("That cannot be done in this conversation.")?;
    if !d.enabled {
        return Err(d.why_not.clone().unwrap_or_else(|| "Not possible right now.".into()));
    }
    let who = conv.with;
    let today = career.date;
    let mut negotiation = None;
    match action {
        Action::Negotiate => {
            let pid = target_player(&conv).ok_or("no player")?;
            let id = negotiate::open(world, career, pid, Some(conv_id))?;
            negotiation = Some(id);
            let n = career.talk.negotiations.iter().find(|n| n.id == id).cloned().ok_or("no negotiation")?;
            if let Some(c) = career.talk.conversations.iter_mut().find(|c| c.id == conv_id) {
                c.negotiation = Some(id);
            }
            if n.rounds.is_empty() {
                let reply = format!("Alright, let's talk numbers. We're looking for {}.", n.ask.summary());
                log(career, conv_id, LogKind::Action, "Let's talk about a contract.", &reply, &format!("Contract talks opened for {}", n.player_name));
            }
        }
        Action::GrantLeave { days } => {
            let Some(pid) = target_player(&conv) else { return Err("no player".into()) };
            let days = days.clamp(1, 14);
            let back = today.add_days(i64::from(days));
            career.talk.comms.leave.insert(pid, back);
            let wanted = conv.subject == Subject::Leave || career.talk.mood(pid) < 0;
            let m = scaled(if wanted { 7 } else { 3 }, conv.fit).min(chat::MOOD_CAP());
            let rel_d = scaled(3, conv.fit);
            career.talk.shift_mood(pid, m);
            relations::adjust(career, who, Who::User, rel_d, 0, 0);
            let games: Vec<String> = career
                .season
                .fixtures
                .iter()
                .filter(|f| (f.home == career.club_id || f.away == career.club_id) && f.result.is_none() && f.date >= today && f.date < back)
                .map(|f| super::day_text(f.date))
                .collect();
            let text = format!("Time off until {}", super::day_text(back));
            comms::commit(world, career, who, CommitKind::Action, text.clone(), Some(back), Some(conv_id));
            let reply = if wanted { "Thank you, boss. I really needed this." } else { "Oh. Thanks, boss. I'll come back fresh." };
            log_with_reaction(
                career,
                conv_id,
                who,
                LogKind::Action,
                &format!("Take {days} days off. Clear your head."),
                reply,
                &text,
                m,
                rel_d,
                0,
                if wanted { -3 } else { -2 },
                "Granted time off",
            );
            if !games.is_empty() {
                chat::note_in(
                    career,
                    conv_id,
                    None,
                    None,
                    Some(LogEntry { kind: LogKind::Warning, text: format!("He will miss the game on {}.", games.join(", ")) }),
                );
            }
        }
        Action::PromiseContract => {
            let pid = target_player(&conv).ok_or("no player")?;
            let due = today.add_days(30);
            let text = "A new contract offer within 30 days".to_string();
            comms::commit(world, career, Who::Player(pid), CommitKind::Promise, text.clone(), Some(due), Some(conv_id));
            let m = scaled(4, conv.fit);
            let rel_d = scaled(2, conv.fit);
            career.talk.shift_mood(pid, m);
            relations::adjust(career, who, Who::User, rel_d, 0, 0);
            log_with_reaction(
                career,
                conv_id,
                who,
                LogKind::Promise,
                "We'll put a new contract in front of you within a month.",
                "Good. I'll hold you to that.",
                &format!("{text} (by {})", super::day_text(due)),
                m,
                rel_d,
                0,
                -2,
                "Promised contract talks",
            );
        }
        Action::PromiseNoSale => {
            let pid = target_player(&conv).ok_or("no player")?;
            let due = market::window_closes(today).unwrap_or_else(|| today.add_days(120)).max(today.add_days(30));
            let text = format!("Not to sell him before {}", super::day_text(due));
            comms::commit(world, career, Who::Player(pid), CommitKind::Promise, text.clone(), Some(due), Some(conv_id));
            let m = scaled(3, conv.fit);
            let rel_d = scaled(2, conv.fit);
            career.talk.shift_mood(pid, m);
            relations::adjust(career, who, Who::User, rel_d, 0, 0);
            log_with_reaction(
                career,
                conv_id,
                who,
                LogKind::Promise,
                "He's not for sale. You have my word.",
                "That's good to hear.",
                &text,
                m,
                rel_d,
                0,
                -2,
                "Backed to stay at club",
            );
        }
        Action::TransferList | Action::RemoveFromList => {
            let pid = target_player(&conv).ok_or("no player")?;
            let list = action == Action::TransferList;
            market::set_listing(world, career, pid, list, false)?;
            let m = if list { -10 } else { 5 };
            career.talk.shift_mood(pid, m);
            let (said, reply, text, reason) = if list {
                ("We're going to listen to offers for you.", "So that's it, then. Fine.", "Put on the transfer list", "Put on transfer list")
            } else {
                ("You're off the list. You're part of our plans.", "Right. Good. Thanks.", "Taken off the transfer list", "Taken off transfer list")
            };
            log_with_reaction(career, conv_id, who, LogKind::Action, said, reply, text, m, 0, 0, if list { 2 } else { -2 }, reason);
        }
        Action::ScoutPlayer { player } => {
            let ready = market::scout(world, career, player)?;
            let pname = world.player(player).map(|p| p.person.full_name()).unwrap_or_default();
            let text = format!("Scouting {pname}: a report is due on {}", super::day_text(ready));
            comms::commit(world, career, who, CommitKind::Action, text.clone(), Some(ready), Some(conv_id));
            log(career, conv_id, LogKind::Action, &format!("Go and watch {pname} for me."), "Will do. I'll report back.", &text);
        }
        Action::ScoutClub { club } => {
            let Kind::Staff { staff } = conv.kind else { return Err("Only a scout can do that.".into()) };
            let brief =
                crate::career::recruit::Brief { position: None, min_age: None, max_age: None, max_value: None, max_wage: None, target: Default::default() };
            crate::career::recruit::assign(world, career, staff, crate::career::recruit::Focus::Club { id: club }, brief, Some(2))?;
            let cname = world.club(club).map(|c| c.name.clone()).unwrap_or_default();
            let text = format!("Watching {cname} for two months");
            comms::commit(world, career, who, CommitKind::Action, text.clone(), Some(today.add_days(60)), Some(conv_id));
            log(career, conv_id, LogKind::Action, &format!("Spend some time at {cname}."), "On it. I'll file reports as I go.", &text);
        }
        Action::ExtraTraining => {
            let pid = target_player(&conv).ok_or("no player")?;
            let p = world.player(pid).ok_or("no player")?;
            let rel = relations::get(world, career, who, Who::User);
            let pt = career.training.players.entry(pid).or_default();
            let tired = pt.jaded > 0.68;
            let willing = !tired && (p.hidden.personality.professionalism >= 50 || rel.trust >= 0);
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
                relations::adjust(career, who, Who::User, 1, 1, 0);
                log_with_reaction(
                    career,
                    conv_id,
                    who,
                    LogKind::Action,
                    "Stay back after training today — I want some extra work on the grass.",
                    "No problem, boss. I'll grab a bag of balls and stay out an extra hour.",
                    "Stayed back for extra training today (+sharpness & drill progress)",
                    0,
                    1,
                    1,
                    -1,
                    "Accepted extra training",
                );
            } else {
                career.talk.shift_mood(pid, -2);
                let reply = if tired {
                    "Gaffer, my legs are completely gone already. I need recovery, not another session."
                } else {
                    "I've already put a full shift in today, boss. I'm heading in."
                };
                log_with_reaction(
                    career,
                    conv_id,
                    who,
                    LogKind::Warning,
                    "Stay back after training today — I want some extra work on the grass.",
                    reply,
                    "Declined extra training today",
                    -2,
                    0,
                    0,
                    1,
                    "Declined extra training",
                );
            }
        }
        Action::RequestKickfeedPost => {
            let pid = target_player(&conv).ok_or("no player")?;
            let p = world.player(pid).ok_or("no player")?;
            let rel = relations::get(world, career, who, Who::User);
            let willing = rel.trust >= -10 && (p.hidden.personality.controversy >= 60 || p.hidden.personality.professionalism >= 65 || rel.trust >= 15);
            if willing {
                use crate::career::kickfeed::{self, Author, Draft, PostKind, Tone};
                let cname = world.club(career.club_id).map(|c| c.name.as_str()).unwrap_or("the club");
                let caption = format!("Putting in the extra shift on the grass today for {cname}. Ready for the next one! ⚽🔥");
                let scene = format!("candid photo of {} smiling in training kit on the pitch after an extra session", p.person.full_name());
                let d = Draft::new(Author::Player(pid), PostKind::Social, Tone::Happy, caption.clone(), 3)
                    .topic("manager request")
                    .photo(Author::Player(pid), "portrait", scene);
                kickfeed::publish(world, career, d);
                relations::adjust(career, who, Who::User, 1, 0, 0);
                log_with_reaction(
                    career,
                    conv_id,
                    who,
                    LogKind::Action,
                    "Put something up on KickFeed for the supporters today — give them a lift.",
                    "Yeah, sure thing boss! I'll snap a quick photo after training and post it now.",
                    &format!("Posted a photo on KickFeed: \"{caption}\""),
                    0,
                    1,
                    0,
                    -1,
                    "Backed supporter post",
                );
            } else {
                log(
                    career,
                    conv_id,
                    LogKind::Info,
                    "Put something up on KickFeed for the supporters today.",
                    "I'd rather keep my head down and stay off KickFeed right now, boss.",
                    "Declined to post on KickFeed",
                );
            }
        }
        Action::ShortlistPlayer { player } => {
            if !career.market.shortlist.contains(&player) {
                career.market.shortlist.push(player);
            }
            let pname = world.player(player).map(|p| p.person.full_name()).unwrap_or_default();
            let text = format!("Added {pname} to the transfer shortlist");
            comms::commit(world, career, who, CommitKind::Action, text.clone(), None, Some(conv_id));
            log(career, conv_id, LogKind::Action, &format!("Let's put {pname} on our transfer shortlist."), "Done — I'll keep a close eye on him.", &text);
        }
        Action::PromiseStaffRaise => {
            let text = "An improved contract and pay rise".to_string();
            let due = today.add_days(30);
            comms::commit(world, career, who, CommitKind::Promise, text.clone(), Some(due), Some(conv_id));
            let rel_d = scaled(5, conv.fit);
            let resp_d = scaled(3, conv.fit);
            relations::adjust(career, who, Who::User, rel_d, resp_d, 0);
            log_with_reaction(
                career,
                conv_id,
                who,
                LogKind::Promise,
                "You've earned a pay rise. We'll draw up improved terms for you.",
                "That means a lot — thank you. Send the paperwork over when it's ready.",
                &format!("Promised: {text}"),
                0,
                rel_d,
                resp_d,
                -2,
                "Promised pay rise",
            );
        }
        Action::PromiseBid => {
            let pid = target_player(&conv).ok_or("no player")?;
            let pname = world.player(pid).map(|p| p.person.full_name()).unwrap_or_else(|| "the player".into());
            let due = today.add_days(14);
            let text = format!("Submit a transfer bid for {pname} within 14 days");
            comms::commit_with_spec(
                world,
                career,
                who,
                CommitKind::Promise,
                text.clone(),
                Some(due),
                Some(conv_id),
                Some(comms::PromiseSpec::MakeBid { player: pid }),
            );
            let rel_d = scaled(3, conv.fit);
            let resp_d = scaled(2, conv.fit);
            relations::adjust(career, who, Who::User, rel_d, resp_d, 0);
            log_with_reaction(
                career,
                conv_id,
                who,
                LogKind::Promise,
                &format!("We're serious about {pname} — I'll submit a formal transfer bid within two weeks."),
                "Good to hear. Put the bid in to his club and we'll be ready to talk terms.",
                &text,
                0,
                rel_d,
                resp_d,
                -1,
                "Committed to formal bid",
            );
        }
        Action::PromiseHoldOffer => {
            let pid = target_player(&conv).ok_or("no player")?;
            let pname = world.player(pid).map(|p| p.person.full_name()).unwrap_or_else(|| "the player".into());
            let due = today.add_days(3);
            let text = format!("Submit a formal transfer offer for {pname} within 3 days");
            comms::commit_with_spec(
                world,
                career,
                who,
                CommitKind::Promise,
                text.clone(),
                Some(due),
                Some(conv_id),
                Some(comms::PromiseSpec::MakeBid { player: pid }),
            );
            let rel_d = scaled(3, conv.fit);
            let resp_d = scaled(2, conv.fit);
            relations::adjust(career, who, Who::User, rel_d, resp_d, 0);
            let shifted = career.talk.shift_fee_adj(pid, -2);
            let reply = if shifted < 0 {
                format!("Fair enough — we'll give you 72 hours to table a formal bid for {pname}, and we can show a little flexibility if the structure is clean.")
            } else {
                format!("Understood — you have 72 hours to put a formal offer on the table for {pname}.")
            };
            log_with_reaction(
                career,
                conv_id,
                who,
                LogKind::Promise,
                &format!("Give us 72 hours — we'll put a formal offer on the table for {pname}."),
                &reply,
                &text,
                0,
                rel_d,
                resp_d,
                -1,
                "Promised 72h offer",
            );
        }
        Action::Summon => {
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
            log(
                career,
                conv_id,
                LogKind::Action,
                prompt_line,
                reply_line,
                &msg,
            );
        }
    }
    let c = career.talk.conversations.iter().find(|c| c.id == conv_id).cloned().ok_or("no such conversation")?;
    Ok(Done { conversation: chat::view(world, career, &c), negotiation })
}
