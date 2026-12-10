//! AI-led chats: the language model reads the whole conversation, decides
//! how the person reacts, writes the reply, and returns a verdict of what
//! changes. The game says which changes are allowed for this person and how
//! far each may go; it applies the verdict inside those caps. A verdict it
//! cannot read changes nothing.
//!
//! What can change uses the names FM players know: morale, happiness,
//! relationship with you, respect, patience, promises, favoured or disliked
//! personnel, and (agents) the wage demand. The numbers stay hidden; the
//! player sees the usual words.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::chat::{Conversation, Kind};

crate::knobs! {
    KNOBS in "verdict", group "ai", section "AI-led chats";
    /// 1 = with AI on, the model decides how people react and what changes (inside the caps here); 0 = the game's own rules decide, as with AI off.
    pub AI_DECIDES: u8 = 1 => [0, 1];
    /// Most a single reply can move a player's morale (the chat as a whole is capped by "Private chats > mood cap").
    pub MORALE_TURN: i32 = 6 => [0, 30];
    /// Most a single reply can move a player's happiness from talks with you (a slow, lasting boost or knock).
    pub HAPPINESS_TURN: i32 = 3 => [0, 20];
    /// Most a whole chat can move a player's happiness from talks with you.
    pub HAPPINESS_CHAT: i32 = 8 => [0, 40];
    /// Most a single reply can move someone's relationship with you (hidden, shown in words).
    pub RELATIONSHIP_TURN: i32 = 4 => [0, 25];
    /// Most a whole chat can move someone's relationship with you.
    pub RELATIONSHIP_CHAT: i32 = 10 => [0, 50];
    /// Most a single reply can move someone's respect for you.
    pub RESPECT_TURN: i32 = 4 => [0, 25];
    /// Most a whole chat can move someone's respect for you.
    pub RESPECT_CHAT: i32 = 10 => [0, 50];
    /// Most patience a single reply can add or take (on top of the one each exchange costs).
    pub PATIENCE_TURN: i32 = 2 => [0, 5];
}

crate::knobs! {
    CHAT_KNOBS in "verdict_chat", group "ai", section "AI-led chats";
    /// Most an agent's wage demand can move in one reply, in percent (down when persuaded, up when annoyed).
    pub WAGE_TURN: i32 = 3 => [0, 15];
    /// Most an agent's wage demand can go up in one chat, in percent (coming down is capped per season by "Private chats > concession cap").
    pub WAGE_UP_CHAT: i32 = 6 => [0, 30];
    /// Most a team meeting reply can move the whole squad's morale (the meeting is capped by "Private chats > squad cap").
    pub SQUAD_TURN: i32 = 3 => [0, 10];
    /// Most a single reply can move the board's confidence (owner chats).
    pub BOARD_TURN: f32 = 1.0 => [0.0, 5.0];
    /// Most a whole chat can move the board's confidence.
    pub BOARD_CHAT: f32 = 3.0 => [0.0, 15.0];
    /// Happiness a player gets while he counts you among his favoured personnel (negative while you are disliked).
    pub FAVOURED_HAPPINESS: i32 = 4 => [0, 15];
    /// Share of the happiness from talks that fades each week, in percent.
    pub HAPPINESS_FADE: i32 = 20 => [0, 100];
    /// Most a selling club rep's asking price can move in one reply, in percent (negative = softer, positive = harder).
    pub ASKING_TURN: i32 = 4 => [0, 12];
    /// Most a selling club rep's asking price can move across one chat, in percent.
    pub ASKING_CHAT: i32 = 8 => [0, 20];
    /// Most a target player's transfer interest can shift in one reply.
    pub INTEREST_TURN: i32 = 6 => [0, 20];
    /// Most a target player's transfer interest can shift across one chat.
    pub INTEREST_CHAT: i32 = 15 => [0, 30];
}

/// One kind of change the model may return.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Change {
    Morale,
    Happiness,
    Relationship,
    Respect,
    Patience,
    WageDemand,
    AskingPrice,
    TransferInterest,
    SquadMorale,
    BoardConfidence,
    Promise,
    ContractInterest,
    ViewOfYou,
    Action,
    ExtraTraining,
    CoachingImprint,
    GrantLeave,
    TrainingAdjust,
    KickfeedPost,
    ShowScreen,
    SuggestOffer,
    Summon,
    Share,
    Resolved,
    Close,
}

impl Change {
    pub fn key(self) -> &'static str {
        match self {
            Change::Morale => "morale",
            Change::Happiness => "happiness",
            Change::Relationship => "relationship",
            Change::Respect => "respect",
            Change::Patience => "patience",
            Change::WageDemand => "wage_demand",
            Change::AskingPrice => "asking_price",
            Change::TransferInterest => "transfer_interest",
            Change::SquadMorale => "squad_morale",
            Change::BoardConfidence => "board_confidence",
            Change::Promise => "promise",
            Change::ContractInterest => "contract_interest",
            Change::ViewOfYou => "view_of_you",
            Change::Action => "action",
            Change::ExtraTraining => "extra_training",
            Change::CoachingImprint => "coaching_imprint",
            Change::GrantLeave => "grant_leave",
            Change::TrainingAdjust => "training_adjust",
            Change::KickfeedPost => "kickfeed_post",
            Change::ShowScreen => "show_screen",
            Change::SuggestOffer => "suggest_offer",
            Change::Summon => "summon",
            Change::Share => "share",
            Change::Resolved => "resolved",
            Change::Close => "close",
        }
    }
}

/// What the model may change in a chat of this kind.
pub fn allowed(kind: Kind) -> Vec<Change> {
    use Change::*;
    match kind {
        Kind::Player { .. } => vec![Morale, Happiness, Relationship, Respect, Patience, TransferInterest, Promise, ContractInterest, ViewOfYou, ExtraTraining, CoachingImprint, GrantLeave, KickfeedPost, ShowScreen, Summon, Share, Resolved, Close],
        Kind::Agent { .. } => vec![Relationship, Respect, Patience, WageDemand, TransferInterest, Promise, ContractInterest, ShowScreen, SuggestOffer, Share, Resolved, Close],
        Kind::ClubRep { .. } => vec![Relationship, Respect, Patience, AskingPrice, SuggestOffer, Promise, ShowScreen, Share, Resolved, Close],
        Kind::Staff { .. } => vec![Relationship, Respect, Patience, Promise, ContractInterest, ViewOfYou, Action, TrainingAdjust, ShowScreen, SuggestOffer, Summon, Share, Resolved, Close],
        Kind::Owner { .. } => vec![Relationship, Respect, Patience, BoardConfidence, Promise, ShowScreen, Resolved, Close],
        Kind::Team => vec![SquadMorale, Morale, Relationship, Respect, Patience, Promise, ExtraTraining, ShowScreen, Resolved, Close],
        Kind::Guardian { .. } => vec![Relationship, Respect, Patience, TransferInterest, Promise, ShowScreen, Share, Resolved, Close],
        Kind::Press { .. } => vec![],
    }
}

/// A KickFeed post a player agreed to publish during a conversation.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct KickfeedDraft {
    pub caption: String,
    pub photo_scene: Option<String>,
}

/// A screen, profile, or player comparison an NPC wants to pull up to illustrate their point.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ShowScreenDraft {
    pub target: String,
    pub reason: Option<String>,
}

/// A structured transfer or loan offer proposed in chat that can be loaded directly into OfferForm.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SuggestedOffer {
    #[serde(default)]
    pub player_id: crate::model::Id,
    #[serde(default)]
    pub loan: bool,
    #[serde(default)]
    pub fee: i64,
    #[serde(default = "default_one_u8")]
    pub installments: u8,
    #[serde(default)]
    pub sell_on_pct: u8,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub buy_back_fee: Option<i64>,
    #[serde(default)]
    pub loan_wage_pct: u8,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub option_to_buy: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
}

fn default_one_u8() -> u8 {
    1
}

/// The model's verdict, as read. Numbers are whole points (board
/// confidence may have a decimal).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Verdict {
    pub nums: BTreeMap<Change, f64>,
    /// "playing_time", "drop:<name>", "sell:<name>", "sign:<pos>", "new_contract", "make_bid", "no_sale", "target:<metric>:<n>:<games>:<reward>", or a short promise in words.
    pub promise: Option<String>,
    /// True when the NPC welcomed a pay rise / new contract offer and wants formal terms tabled.
    pub contract_interest: bool,
    /// "favoured", "disliked" or "neutral".
    pub view_of_you: Option<String>,
    /// "scout", "second_look", or "shortlist" (staff, about someone mentioned).
    pub action: Option<String>,
    /// Extra training session agreed to today ("finishing", "passing", "defending", "fitness", "set_pieces", "general").
    pub extra_training: Option<String>,
    /// Short-term film-room behavioral commitment ("pass_to:<Name>", "shoot_less", "track_back").
    pub coaching_imprint: Option<String>,
    /// Number of days of rest/leave granted by the manager (1..=14) when accepted by the player.
    pub grant_leave: Option<u8>,
    /// Staff training adjustment agreed to in chat ("recovery", "light_technical", "set_pieces", "tactical", "rest_tired").
    pub training_adjust: Option<String>,
    /// A KickFeed post (with optional photo scene) the player agreed to publish right now.
    pub kickfeed_post: Option<KickfeedDraft>,
    /// A screen, player profile, or comparison the NPC wants to show on screen.
    pub show_screen: Option<ShowScreenDraft>,
    /// A structured transfer or loan offer proposed in chat for the Offer Form.
    pub suggest_offer: Option<SuggestedOffer>,
    /// Where the NPC agreed to come meet the manager right now ("office", "training_ground", "boardroom", "here").
    pub summon: Option<String>,
    /// A fact id marked [may share].
    pub share: Option<u32>,
    /// "settled", "deferred", or "open" when the conversation's main topic is resolved.
    pub resolved: Option<String>,
    /// "goodbye" (a natural end) or "walk_out" (they have had enough).
    pub close: Option<String>,
}

fn num(v: &Value) -> Option<f64> {
    match v {
        Value::Number(n) => n.as_f64(),
        Value::String(s) => s.trim().trim_start_matches('+').parse::<f64>().ok(),
        Value::Null => None,
        _ => None,
    }
    .filter(|x| x.is_finite())
}

fn text(v: &Value) -> Option<String> {
    match v {
        Value::String(s) => {
            let s = s.trim();
            (!s.is_empty() && s != "null" && s != "none").then(|| s.chars().take(120).collect())
        }
        _ => None,
    }
}

/// Reads a verdict from the `changes` object of a reply. `None` only when
/// `raw` is not an object at all; individual malformed or disallowed keys
/// are skipped gracefully so valid fields from the same turn still apply.
pub fn read(raw: &Value, kind: Kind) -> Option<Verdict> {
    let obj = raw.as_object()?;
    let ok = allowed(kind);
    let mut v = Verdict::default();
    for (k, val) in obj {
        let Some(c) = ok.iter().copied().find(|c| c.key() == k.as_str()) else { continue };
        if val.is_null() {
            continue;
        }
        match c {
            Change::Promise => {
                if let Some(t) = text(val) {
                    v.promise = Some(t);
                }
            }
            Change::ContractInterest => {
                v.contract_interest = match val {
                    Value::Bool(b) => *b,
                    Value::String(s) => matches!(s.trim().to_lowercase().as_str(), "true" | "yes" | "open" | "interested"),
                    _ => false,
                };
            }
            Change::ViewOfYou => {
                if let Some(t) = text(val).map(|s| s.to_lowercase()) {
                    if ["favoured", "disliked", "neutral"].contains(&t.as_str()) {
                        v.view_of_you = Some(t);
                    }
                }
            }
            Change::Action => {
                if let Some(t) = text(val).map(|s| s.to_lowercase()) {
                    if ["scout", "second_look", "shortlist"].contains(&t.as_str()) {
                        v.action = Some(t);
                    }
                }
            }
            Change::ExtraTraining => {
                if let Some(t) = text(val).map(|s| s.to_lowercase().replace(' ', "_")) {
                    let clean = match t.as_str() {
                        "finishing" | "shooting" => "finishing",
                        "passing" | "ball_control" | "technique" => "passing",
                        "defending" | "tackling" => "defending",
                        "fitness" | "conditioning" | "stamina" => "fitness",
                        "set_pieces" | "free_kicks" | "penalties" => "set_pieces",
                        _ => "general",
                    };
                    v.extra_training = Some(clean.into());
                }
            }
            Change::CoachingImprint => {
                if let Some(t) = text(val) {
                    let l = t.to_lowercase();
                    if l.starts_with("pass_to:") || matches!(l.as_str(), "shoot_less" | "track_back") {
                        v.coaching_imprint = Some(t);
                    }
                }
            }
            Change::GrantLeave => {
                if let Some(days) = num(val) {
                    let d = days.round() as i32;
                    if d >= 1 {
                        v.grant_leave = Some(d.clamp(1, 14) as u8);
                    }
                }
            }
            Change::TrainingAdjust => {
                if let Some(t) = text(val).map(|s| s.to_lowercase().replace(' ', "_")) {
                    let clean = match t.as_str() {
                        "recovery" | "rest" | "lighter" => "recovery",
                        "light_technical" | "technical" | "ball_work" => "light_technical",
                        "set_pieces" | "set_piece" => "set_pieces",
                        "tactical" | "tactics" | "shape" => "tactical",
                        "rest_tired" | "rest_players" => "rest_tired",
                        _ => continue,
                    };
                    v.training_adjust = Some(clean.into());
                }
            }
            Change::KickfeedPost => {
                if let Some(o) = val.as_object() {
                    let cap = o.get("caption").and_then(Value::as_str).unwrap_or("").trim();
                    if !cap.is_empty() {
                        let scene = o
                            .get("photo_scene")
                            .and_then(Value::as_str)
                            .map(str::trim)
                            .filter(|s| !s.is_empty() && *s != "null" && *s != "none")
                            .map(|s| s.chars().take(180).collect());
                        v.kickfeed_post = Some(KickfeedDraft { caption: cap.chars().take(240).collect(), photo_scene: scene });
                    }
                } else if let Some(cap) = text(val) {
                    v.kickfeed_post = Some(KickfeedDraft { caption: cap, photo_scene: None });
                }
            }
            Change::ShowScreen => {
                if let Some(o) = val.as_object() {
                    let target = o
                        .get("target")
                        .or_else(|| o.get("screen"))
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .trim();
                    if !target.is_empty() && target != "null" && target != "none" {
                        let reason = o
                            .get("reason")
                            .or_else(|| o.get("label"))
                            .and_then(Value::as_str)
                            .map(str::trim)
                            .filter(|s| !s.is_empty() && *s != "null" && *s != "none")
                            .map(|s| s.chars().take(90).collect());
                        v.show_screen = Some(ShowScreenDraft { target: target.chars().take(100).collect(), reason });
                    }
                } else if let Some(target) = text(val) {
                    v.show_screen = Some(ShowScreenDraft { target, reason: None });
                }
            }
            Change::SuggestOffer => {
                if let Some(o) = val.as_object() {
                    let fee = o.get("fee").and_then(parse_fee_val).unwrap_or(0).max(0);
                    let loan = o.get("loan").and_then(Value::as_bool).unwrap_or(false);
                    if fee > 0 || loan {
                        let installments = o.get("installments").and_then(num).map(|x| (x.round() as u8).clamp(1, 3)).unwrap_or(1);
                        let sell_on_pct = o.get("sell_on_pct").and_then(num).map(|x| (x.round() as u8).clamp(0, 30)).unwrap_or(0);
                        let buy_back_fee = o.get("buy_back_fee").and_then(parse_fee_val).filter(|&x| x > 0);
                        let loan_wage_pct = o.get("loan_wage_pct").and_then(num).map(|x| (x.round() as u8).clamp(0, 100)).unwrap_or(if loan { 80 } else { 0 });
                        let option_to_buy = o.get("option_to_buy").and_then(parse_fee_val).filter(|&x| x > 0);
                        let player_id = o.get("player_id").and_then(num).map(|x| x.round() as crate::model::Id).unwrap_or(0);
                        let label = o.get("label").and_then(text);
                        v.suggest_offer = Some(SuggestedOffer {
                            player_id,
                            loan,
                            fee,
                            installments,
                            sell_on_pct,
                            buy_back_fee,
                            loan_wage_pct,
                            option_to_buy,
                            label,
                        });
                    }
                }
            }
            Change::Summon => {
                if let Some(t) = text(val).map(|s| s.to_lowercase().replace([' ', '-'], "_")) {
                    let clean = match t.as_str() {
                        "office" | "my_office" | "desk" => "office",
                        "training_ground" | "training" | "pitch" => "training_ground",
                        "boardroom" | "board" => "boardroom",
                        "academy" => "academy",
                        "here" | "yes" | "true" | "come" => "here",
                        _ => continue,
                    };
                    v.summon = Some(clean.into());
                } else if matches!(val, Value::Bool(true)) {
                    v.summon = Some("here".into());
                }
            }
            Change::Share => {
                if let Some(fid) = num(val) {
                    if fid >= 0.0 {
                        v.share = Some(fid as u32);
                    }
                }
            }
            Change::Resolved => {
                if let Some(t) = text(val).map(|s| s.to_lowercase()) {
                    if ["settled", "deferred", "open"].contains(&t.as_str()) {
                        v.resolved = Some(t);
                    }
                }
            }
            Change::Close => {
                if let Some(t) = text(val).map(|s| s.to_lowercase()) {
                    if ["goodbye", "walk_out"].contains(&t.as_str()) {
                        v.close = Some(t);
                    }
                }
            }
            _ => {
                if let Some(n) = num(val) {
                    v.nums.insert(c, n);
                }
            }
        }
    }
    Some(v)
}

fn parse_fee_val(v: &Value) -> Option<i64> {
    if let Some(n) = num(v) {
        return Some(n.round() as i64);
    }
    let s = v.as_str()?.trim().to_lowercase().replace(['£', ',', ' '], "");
    if s.is_empty() || s == "null" || s == "none" {
        return None;
    }
    let (digits, mult) = if let Some(d) = s.strip_suffix('m') {
        (d, 1_000_000.0)
    } else if let Some(d) = s.strip_suffix('k') {
        (d, 1_000.0)
    } else {
        (s.as_str(), 1.0)
    };
    digits.parse::<f64>().ok().filter(|x| x.is_finite() && *x >= 0.0).map(|x| (x * mult).round() as i64)
}

fn cap_turn(c: Change) -> f64 {
    match c {
        Change::Morale => f64::from(MORALE_TURN()),
        Change::Happiness => f64::from(HAPPINESS_TURN()),
        Change::Relationship => f64::from(RELATIONSHIP_TURN()),
        Change::Respect => f64::from(RESPECT_TURN()),
        Change::Patience => f64::from(PATIENCE_TURN()),
        Change::WageDemand => f64::from(WAGE_TURN()),
        Change::AskingPrice => f64::from(ASKING_TURN()),
        Change::TransferInterest => f64::from(INTEREST_TURN()),
        Change::SquadMorale => f64::from(SQUAD_TURN()),
        Change::BoardConfidence => f64::from(BOARD_TURN()),
        _ => 0.0,
    }
}

/// The chat-wide cap for a change (None: capped elsewhere or not at all).
fn cap_chat(c: Change) -> Option<f64> {
    match c {
        Change::Happiness => Some(f64::from(HAPPINESS_CHAT())),
        Change::Relationship => Some(f64::from(RELATIONSHIP_CHAT())),
        Change::Respect => Some(f64::from(RESPECT_CHAT())),
        Change::AskingPrice => Some(f64::from(ASKING_CHAT())),
        Change::TransferInterest => Some(f64::from(INTEREST_CHAT())),
        Change::BoardConfidence => Some(f64::from(BOARD_CHAT())),
        _ => None,
    }
}

/// A number from the verdict inside its caps: per reply, and what is left
/// of the chat's allowance given `moved` so far.
pub fn capped(v: &Verdict, c: Change, moved: &BTreeMap<String, f64>) -> f64 {
    let Some(&x) = v.nums.get(&c) else { return 0.0 };
    let t = cap_turn(c);
    let mut x = x.clamp(-t, t);
    if let Some(chat) = cap_chat(c) {
        let so_far = moved.get(c.key()).copied().unwrap_or(0.0);
        x = x.clamp(-chat - so_far, chat - so_far);
        // Already past the cap one way: no further movement that way.
        if (so_far >= chat && x > 0.0) || (so_far <= -chat && x < 0.0) {
            x = 0.0;
        }
    }
    if c == Change::BoardConfidence {
        (x * 10.0).round() / 10.0
    } else {
        x.round()
    }
}

/// The part of the prompt that tells the model what it decides and what it
/// may change, with the ranges for this chat.
pub fn instructions(conv: &Conversation, shareable: &[u32]) -> String {
    let ok = allowed(conv.kind);
    let range = |c: Change| {
        let t = cap_turn(c);
        if c == Change::BoardConfidence {
            format!("-{t:.1} to {t:.1}")
        } else {
            format!("-{t:.0} to {t:.0}")
        }
    };
    let mut lines: Vec<String> = Vec::new();
    for c in &ok {
        let line = match c {
            Change::Morale => format!("\"morale\": {} (how this changes your mood right now)", range(*c)),
            Change::Happiness => format!("\"happiness\": {} (a lasting change in how happy you are at the club; only for things that really matter)", range(*c)),
            Change::Relationship => format!("\"relationship\": {} (how much you trust and like them)", range(*c)),
            Change::Respect => format!("\"respect\": {} (how much you respect them as a professional)", range(*c)),
            Change::Patience => format!("\"patience\": {} (+ if you are enjoying the talk, - if it is wearing thin)", range(*c)),
            Change::WageDemand => format!("\"wage_demand\": {} (percent; negative = you soften your client's wage demand, positive = you push it up)", range(*c)),
            Change::AskingPrice => format!("\"asking_price\": {} (percent; negative = you soften your club's asking price after a strong pitch, positive = you harden your stance after insulting lowballs or bad faith)", range(*c)),
            Change::TransferInterest => format!("\"transfer_interest\": {} (for an external target: + if their tactical role/project pitch makes you keener to join, - if their pitch puts you off)", range(*c)),
            Change::SquadMorale => format!("\"squad_morale\": {} (the whole squad's mood)", range(*c)),
            Change::BoardConfidence => format!("\"board_confidence\": {} (the board's confidence in them)", range(*c)),
            Change::Promise => "\"promise\": if they made a clear promise, use \"playing_time\", \"drop:<Player Name>\", \"sell:<Player Name>\", \"sign:<Position>\", \"new_contract\", \"make_bid\" (if promising to submit a transfer bid for an external player), \"no_sale\", or for a conditional target like '3 goals in 10 games for a new contract' use \"target:goals:3:10:new_contract\" (metrics: goals|assists|clean_sheets; rewards: new_contract|starting_spot), or a few words for another clear promise; else null".into(),
            Change::ContractInterest => "\"contract_interest\": true if they offered you a pay rise or new contract and you welcome it (also set \"promise\": \"new_contract\" if they committed to offering a deal soon); else false".into(),
            Change::ViewOfYou => "\"view_of_you\": \"favoured\" / \"disliked\" only when this talk truly changes whether they are one of your favoured or disliked people; else null".into(),
            Change::Action => "\"action\": \"scout\" if asked to scout a player or club mentioned and you are a scout, \"second_look\" if asked to look again at a player you rated, \"shortlist\" if you agree to add a mentioned target to the shortlist; else null".into(),
            Change::ExtraTraining => "\"extra_training\": \"finishing\"|\"passing\"|\"defending\"|\"fitness\"|\"set_pieces\"|\"general\" ONLY if asked to stay back for extra training today AND you agree (refuse in character and use null if tired, unhappy or unwilling); else null".into(),
            Change::CoachingImprint => "\"coaching_imprint\": \"pass_to:<Teammate Name>\"|\"shoot_less\"|\"track_back\" ONLY when reviewing a genuine match-film mistake AND you genuinely accept the manager's coaching point to adjust your play over the next few matches (use null if you disagree, if the boss misread the tape, or if you scored); else null".into(),
            Change::GrantLeave => "\"grant_leave\": number of days off (1 to 14) ONLY if the manager explicitly granted you days off / a holiday and you accept; else null".into(),
            Change::TrainingAdjust => "\"training_adjust\": \"recovery\"|\"light_technical\"|\"set_pieces\"|\"tactical\"|\"rest_tired\" ONLY when the manager explicitly approves a training/recovery adjustment you suggested (e.g. 'ok, do it'); else null".into(),
            Change::KickfeedPost => "\"kickfeed_post\": {\"caption\": \"your KickFeed post text\", \"photo_scene\": \"optional candid photo scene description, e.g. practising free kicks on the training pitch, or smiling with his partner at a cafe\"} ONLY if asked to post or share a photo on KickFeed AND you agree based on your personality and trust (private/annoyed players can politely decline and use null); else null".into(),
            Change::ShowScreen => "\"show_screen\": screen key or {\"target\": \"...\", \"reason\": \"short label\"} ONLY when you want to pull up a board/screen/profile/comparison/prospect from your allowed list to illustrate your point; else null".into(),
            Change::SuggestOffer => "\"suggest_offer\": {\"fee\": 135000000, \"installments\": 2, \"sell_on_pct\": 15, \"loan\": false, \"loan_wage_pct\": 80, \"option_to_buy\": null, \"label\": \"short label\"} ONLY when you are proposing a concrete transfer or loan structure for the manager to load into the Offer Form; else null".into(),
            Change::Summon => "\"summon\": \"office\"|\"training_ground\"|\"here\" ONLY when on the phone and the manager asks you to come meet them right now AND you are able to come; else null".into(),
            Change::Share if !shareable.is_empty() => "\"share\": the id of a fact marked [may share] if you decide to tell it; else null".into(),
            Change::Share => continue,
            Change::Resolved => "\"resolved\": \"settled\" if the main issue or request you came about is now clearly resolved, \"deferred\" if you agreed to revisit it later, else null".into(),
            Change::Close => "\"close\": \"goodbye\" when the talk has naturally ended, \"walk_out\" if you have had enough and leave; else null".into(),
        };
        lines.push(format!("  {line}"));
    }
    format!(
        "You decide how you react, from who you are, what you know, how you feel and the whole conversation so far. \
         Judge what they meant, not single words: a mixed or sarcastic line is not praise. Repeating the same thing again works less each time. \
         Then say what changed. Use 0 or leave a key out when nothing changed; most replies change little, big swings are for big moments. \
         Allowed changes:\n{}\n\
         Answer with JSON only: {{\"reply\": \"...\", \"tone\": \"calm|warm|annoyed|angry|evasive|excited\", \"pace\": \"slow|normal|fast\", \"changes\": {{...}}}}.",
        lines.join("\n")
    )
}

/// Strips leaked JSON verdict key-value fragments (e.g. `"morale": -2, "happiness": -1, "patience": -2`)
/// from a spoken AI reply and attempts to recover them as a `serde_json::Value` object.
pub fn strip_leaked_verdict(raw: &str) -> (String, Option<Value>) {
    const KEYS: &[&str] = &[
        "\"morale\":",
        "\"happiness\":",
        "\"relationship\":",
        "\"respect\":",
        "\"patience\":",
        "\"wage_demand\":",
        "\"asking_price\":",
        "\"transfer_interest\":",
        "\"squad_morale\":",
        "\"board_confidence\":",
        "\"show_screen\":",
        "\"suggest_offer\":",
        "\"summon\":",
        "\"resolved\":",
        "\"coaching_imprint\":",
        "\"changes\":",
    ];
    let lower = raw.to_lowercase();
    let mut cut: Option<usize> = None;
    for k in KEYS {
        if let Some(pos) = lower.find(k) {
            cut = Some(cut.map_or(pos, |c| c.min(pos)));
        }
    }
    let Some(pos) = cut else {
        return (raw.trim().to_string(), None);
    };
    // Back up slightly if there's an opening `{` or `VERDICT:` right before the key.
    let prefix = raw[..pos].trim_end();
    let clean = prefix
        .trim_end_matches('{')
        .trim_end_matches("VERDICT:")
        .trim_end_matches("verdict:")
        .trim()
        .to_string();
    let tail = raw[pos..].trim().trim_end_matches('}').trim();
    let candidate = format!("{{{tail}}}");
    let recovered = serde_json::from_str::<Value>(&candidate).ok();
    (clean, recovered)
}

/// Adds `x` to the chat's running total for a change.
pub fn note_moved(moved: &mut BTreeMap<String, f64>, c: Change, x: f64) {
    if x != 0.0 {
        *moved.entry(c.key().to_string()).or_default() += x;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn reads_and_drops_what_the_chat_does_not_allow() {
        let k = Kind::Player { player: 1 };
        let v = read(&json!({"morale": 4, "relationship": "+2", "wage_demand": -3, "promise": "playing_time", "close": null}), k).unwrap();
        assert_eq!(v.nums.get(&Change::Morale), Some(&4.0));
        assert_eq!(v.nums.get(&Change::Relationship), Some(&2.0));
        assert!(!v.nums.contains_key(&Change::WageDemand));
        assert_eq!(v.promise.as_deref(), Some("playing_time"));
    }

    #[test]
    fn broken_verdicts_skip_bad_keys_and_keep_valid_ones() {
        let k = Kind::Player { player: 1 };
        assert!(read(&json!("happy"), k).is_none());
        let v = read(&json!({"morale": "lots", "relationship": 3, "view_of_you": "best mates", "close": "none"}), k).unwrap();
        assert!(!v.nums.contains_key(&Change::Morale));
        assert_eq!(v.nums.get(&Change::Relationship), Some(&3.0));
        assert!(v.view_of_you.is_none());
        assert!(v.close.is_none());
    }

    #[test]
    fn caps_per_reply_and_per_chat() {
        let k = Kind::Player { player: 1 };
        let v = read(&json!({"relationship": 50, "morale": -99}), k).unwrap();
        let mut moved = BTreeMap::new();
        assert_eq!(capped(&v, Change::Morale, &moved), -f64::from(MORALE_TURN()));
        assert_eq!(capped(&v, Change::Relationship, &moved), f64::from(RELATIONSHIP_TURN()));
        moved.insert("relationship".into(), f64::from(RELATIONSHIP_CHAT()) - 1.0);
        assert_eq!(capped(&v, Change::Relationship, &moved), 1.0);
        moved.insert("relationship".into(), f64::from(RELATIONSHIP_CHAT()));
        assert_eq!(capped(&v, Change::Relationship, &moved), 0.0);
    }

    #[test]
    fn parses_extra_training_and_kickfeed_post() {
        let k = Kind::Player { player: 1 };
        let v = read(
            &json!({
                "morale": 2,
                "extra_training": "finishing",
                "kickfeed_post": { "caption": "Staying late on the grass!", "photo_scene": "practising free kicks at sunset" }
            }),
            k,
        )
        .unwrap();
        assert_eq!(v.extra_training.as_deref(), Some("finishing"));
        let post = v.kickfeed_post.expect("kickfeed post");
        assert_eq!(post.caption, "Staying late on the grass!");
        assert_eq!(post.photo_scene.as_deref(), Some("practising free kicks at sunset"));
    }

    #[test]
    fn parses_show_screen_string_and_object() {
        let k = Kind::Staff { staff: 1 };
        let v1 = read(&json!({ "show_screen": "tactics" }), k).unwrap();
        let s1 = v1.show_screen.expect("string show_screen");
        assert_eq!(s1.target, "tactics");
        assert!(s1.reason.is_none());

        let v2 = read(&json!({ "show_screen": { "target": "an:opposition", "reason": "Checking right flank" } }), k).unwrap();
        let s2 = v2.show_screen.expect("object show_screen");
        assert_eq!(s2.target, "an:opposition");
        assert_eq!(s2.reason.as_deref(), Some("Checking right flank"));
    }
}
