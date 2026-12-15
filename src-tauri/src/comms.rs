//! Commands for communication: where the player is, who they can reach and
//! how, messages, @mention search and contract negotiation. The rules live
//! in `fsw_core::talk::{comms, mentions, negotiate}`.

use fsw_core::model::Id;
use fsw_core::talk::chat::{self, Kind, LogEntry, LogKind};
use fsw_core::talk::comms::{self, Commitment, Fit, Message, Method, Occasion, Place, Post, Request, Sent, Subject, Tone};
use fsw_core::talk::mentions::{self, Mention, MentionKind};
use fsw_core::talk::negotiate::{self, Package};
use fsw_core::talk::{self, relations, Who};
use serde::Serialize;
use tauri::State;

use super::{with_career, with_career_read, AppState};

#[derive(Serialize)]
pub struct MethodInfo {
    method: Method,
    label: &'static str,
    pros: &'static str,
    cons: &'static str,
    one_way: bool,
    public: bool,
}

#[derive(Serialize)]
pub struct Contact {
    who: Who,
    name: String,
    role: String,
    /// "squad", "staff", "board" or "agents".
    group: &'static str,
    /// How to start a conversation with them.
    kind: Option<Kind>,
    mood: Option<i8>,
    trust: i8,
    on_leave: bool,
    injured: bool,
    wants_talk: bool,
    talks_this_week: usize,
}

#[derive(Serialize)]
pub struct CommsView {
    place: Place,
    methods: Vec<MethodInfo>,
    subjects: Vec<(Subject, &'static str)>,
    tones: Vec<(Tone, &'static str)>,
    requests: Vec<Request>,
    occasions: Vec<Occasion>,
    commitments: Vec<Commitment>,
    posts: Vec<Post>,
    negotiations: Vec<negotiate::View>,
    contacts: Vec<Contact>,
    can_meet_team: bool,
}

fn contact(w: &fsw_core::model::World, c: &fsw_core::career::Career, who: Who, group: &'static str, kind: Option<Kind>) -> Contact {
    let (mood, injured, on_leave) = match who {
        Who::Player(p) => (Some(c.talk.mood(p)), c.players.get(&p).is_some_and(|s| s.injury_days > 0), comms::on_leave(c, p)),
        _ => (None, false, false),
    };
    Contact {
        who,
        name: talk::name(w, c, who),
        role: talk::role_text(w, c, who),
        group,
        kind,
        mood,
        trust: relations::get(w, c, who, Who::User).trust,
        on_leave,
        injured,
        wants_talk: c.talk.comms.requests.iter().any(|r| r.from == who && r.answered.is_none()),
        talks_this_week: comms::talks_lately(c, who, 7),
    }
}

#[tauri::command(async)]
pub fn comms_view(state: State<AppState>) -> Result<CommsView, String> {
    with_career_read(&state, "comms_view", |w, c, _| {
        let club = c.club_id;
        let mut contacts = Vec::new();
        if !c.seat.owner {
            if let Some(o) = w.club(club).map(|x| x.owner_id) {
                contacts.push(contact(w, c, Who::Owner(o), "board", Some(Kind::Owner { owner: o })));
            }
        }
        for s in w.club_board(club) {
            contacts.push(contact(w, c, Who::Staff(s.id), "board", Some(Kind::Staff { staff: s.id })));
        }
        for s in w.club_staff(club) {
            contacts.push(contact(w, c, Who::Staff(s.id), "staff", Some(Kind::Staff { staff: s.id })));
        }
        let mut squad: Vec<&fsw_core::model::Player> = w.squad(club).collect();
        squad.sort_by_key(|p| std::cmp::Reverse(p.ability));
        for p in &squad {
            contacts.push(contact(w, c, Who::Player(p.id), "squad", Some(Kind::Player { player: p.id })));
        }
        let mut agents: Vec<(Id, Id)> = Vec::new();
        for p in &squad {
            if let (Some(a), None) = (p.agent_id, &p.loan) {
                if !agents.iter().any(|(x, _)| *x == a) {
                    agents.push((a, p.id));
                }
            }
        }
        for d in c.market.deals.iter().filter(|d| d.to == club && d.open()) {
            if let Some(a) = w.player(d.player_id).and_then(|p| p.agent_id) {
                if !agents.iter().any(|(x, _)| *x == a) {
                    agents.push((a, d.player_id));
                }
            }
        }
        for (a, p) in agents {
            let mut ct = contact(w, c, Who::Agent(a), "agents", Some(Kind::Agent { player: p }));
            ct.role = format!("{} (for {})", ct.role, talk::name(w, c, Who::Player(p)));
            contacts.push(ct);
        }
        let mut negotiations: Vec<negotiate::View> = c.talk.negotiations.iter().filter(|n| n.live()).map(|n| negotiate::view(w, c, n)).collect();
        negotiations.extend(c.talk.negotiations.iter().rev().filter(|n| !n.live()).take(10).map(|n| negotiate::view(w, c, n)));
        Ok(CommsView {
            place: comms::place_now(c),
            methods: Method::ALL
                .iter()
                .map(|m| MethodInfo { method: *m, label: m.label(), pros: m.pros(), cons: m.cons(), one_way: m.one_way(), public: m.public() })
                .collect(),
            subjects: Subject::ALL.iter().map(|s| (*s, s.label())).collect(),
            tones: Tone::ALL.iter().map(|t| (*t, t.label())).collect(),
            requests: c.talk.comms.requests.iter().rev().filter(|r| r.answered.is_none()).cloned().collect(),
            occasions: comms::occasions(w, c),
            commitments: c.talk.comms.commitments.iter().rev().take(40).cloned().collect(),
            posts: c.talk.comms.posts.iter().rev().take(20).cloned().collect(),
            negotiations,
            contacts,
            can_meet_team: c.seat.manager || c.seat.owner,
        })
    })
}

#[derive(Serialize)]
pub struct Preview {
    fit: Fit,
    /// Why a face-to-face talk is not possible from here.
    in_person: Option<String>,
    patience: i32,
    go_betweens: Vec<(Who, String)>,
    talks_this_week: usize,
}

/// How a talk would go before starting it.
#[tauri::command(async)]
pub fn comms_preview(state: State<AppState>, who: Who, method: Method, subject: Subject, urgent: bool) -> Result<Preview, String> {
    with_career_read(&state, "comms_preview", |w, c, _| {
        let fit = comms::fit(w, c, who, method, subject);
        let in_person = if method == Method::FaceToFace { comms::can_meet(w, c, who).err() } else { None };
        let patience = comms::patience(w, c, who, method, urgent, fit.factor);
        Ok(Preview { fit, in_person, patience, go_betweens: comms::go_betweens(w, c, who), talks_this_week: comms::talks_lately(c, who, 7) })
    })
}

#[tauri::command(async)]
pub fn comms_send(state: State<AppState>, message: Message) -> Result<Sent, String> {
    with_career(&state, |w, c, _| comms::send(w, c, message))
}

#[tauri::command(async)]
pub fn request_decline(state: State<AppState>, id: u32) -> Result<(), String> {
    with_career(&state, |_, c, _| comms::decline_request(c, id))
}

/// What the player knows about a person at a glance: the hover card and the full profile.
#[derive(Serialize)]
pub struct NpcCard {
    who: Who,
    name: String,
    role: String,
    club: String,
    trust: i8,
    respect: i8,
    mood: Option<i8>,
    injured: bool,
    /// Ratings, preferences and character, grouped (empty for players and you).
    sheet: Vec<fsw_core::attrs::SheetGroup>,
}

#[tauri::command(async)]
pub fn person_card(state: State<AppState>, who: Who) -> Result<NpcCard, String> {
    with_career_read(&state, "person_card", |w, c, _| {
        let rel = relations::get(w, c, who, Who::User);
        let club = talk::club_of(w, c, who).and_then(|id| w.club(id)).map(|x| x.name.clone()).unwrap_or_default();
        let (mood, injured) = match who {
            Who::Player(p) => (Some(c.talk.mood(p)), c.players.get(&p).is_some_and(|s| s.injury_days > 0)),
            _ => (None, false),
        };
        let sheet = if matches!(who, Who::Player(_)) { Vec::new() } else { fsw_core::attrs::sheet(w, who) };
        Ok(NpcCard { who, name: talk::name(w, c, who), role: talk::role_text(w, c, who), club, trust: rel.trust, respect: rel.respect, mood, injured, sheet })
    })
}

/// The hover card for any name: a person, a club, a nation or a competition.
#[tauri::command(async)]
pub fn entity_card(state: State<AppState>, kind: MentionKind, id: Id, code: Option<String>) -> Result<Option<fsw_core::talk::cards::EntityCard>, String> {
    with_career_read(&state, "entity_card", |w, c, _| Ok(fsw_core::talk::cards::card(w, c, kind, id, code.as_deref())))
}

/// The people and clubs the chat links in plain text.
#[tauri::command(async)]
pub fn talk_names(state: State<AppState>) -> Result<Vec<mentions::NameRef>, String> {
    with_career_read(&state, "talk_names", |w, c, _| {
        let t0 = std::time::Instant::now();
        let out = mentions::names(w, c);
        crate::perf::record("talk_names.build", t0.elapsed(), None, Some(format!("{} entries", out.len())));
        Ok(out)
    })
}

#[tauri::command(async)]
pub fn mention_search(state: State<AppState>, query: String, kinds: Option<Vec<MentionKind>>) -> Result<Vec<Mention>, String> {
    with_career_read(&state, "mention_search", |w, c, _| Ok(mentions::search(w, c, &query, &kinds.unwrap_or_default(), 12)))
}

// ------------------------------------------------------------ negotiation

#[derive(Serialize)]
pub struct NegResult {
    view: negotiate::View,
    message: Option<String>,
}

fn neg_view(w: &fsw_core::model::World, c: &fsw_core::career::Career, id: u32, message: Option<String>) -> Result<NegResult, String> {
    let n = c.talk.negotiations.iter().find(|n| n.id == id).ok_or("no such negotiation")?;
    Ok(NegResult { view: negotiate::view(w, c, n), message })
}

/// Mirrors a round of the talks into the conversation it came from.
fn echo(c: &mut fsw_core::career::Career, id: u32, said: Option<String>, outcome: &negotiate::Outcome) {
    let Some((conv, player_name, ask_summary)) = c
        .talk
        .negotiations
        .iter()
        .find(|n| n.id == id)
        .and_then(|n| n.conv.map(|cid| (cid, n.player_name.clone(), n.ask.summary())))
    else {
        return;
    };
    let reply = match outcome.status {
        negotiate::Status::Countered => format!(
            "\"We're not quite there yet for {player_name}. {} Here's what we can work with: {ask_summary}.\"",
            outcome.message
        ),
        negotiate::Status::Agreed => format!(
            "\"That works for us — {player_name} is happy with those terms. {} Just say the word and we'll get it signed.\"",
            outcome.message
        ),
        negotiate::Status::Signed => format!(
            "\"Done and dusted. {player_name} is delighted to get this over the line. {}\"",
            outcome.message
        ),
        negotiate::Status::Collapsed => format!(
            "\"We're too far apart here, gaffer. {} We're going to have to walk away for now.\"",
            outcome.message
        ),
        negotiate::Status::Withdrawn => format!("\"Fair enough, we'll leave talks for {player_name} there for now.\""),
        _ => outcome.message.clone(),
    };
    let log = match outcome.status {
        negotiate::Status::Signed => Some(LogEntry { kind: LogKind::Action, text: outcome.message.clone() }),
        negotiate::Status::Agreed => Some(LogEntry { kind: LogKind::Info, text: format!("Terms agreed for {player_name}; awaiting signature.") }),
        negotiate::Status::Collapsed | negotiate::Status::Withdrawn => Some(LogEntry { kind: LogKind::Warning, text: outcome.message.clone() }),
        _ => None,
    };
    chat::note_in(c, conv, said, Some(reply), log);
}

#[tauri::command(async)]
pub fn negotiation_open(state: State<AppState>, player: Id, conv: Option<u32>) -> Result<NegResult, String> {
    with_career(&state, |w, c, _| {
        let id = negotiate::open(w, c, player, conv)?;
        neg_view(w, c, id, None)
    })
}

#[tauri::command(async)]
pub fn negotiation_get(state: State<AppState>, id: u32) -> Result<NegResult, String> {
    with_career(&state, |w, c, _| neg_view(w, c, id, None))
}

#[tauri::command(async)]
pub fn negotiation_draft(state: State<AppState>, id: u32, package: Package) -> Result<NegResult, String> {
    with_career(&state, |w, c, _| {
        negotiate::save_draft(c, id, package)?;
        neg_view(w, c, id, Some("Draft saved. Nothing has been sent.".into()))
    })
}

#[tauri::command(async)]
pub fn negotiation_send(state: State<AppState>, id: u32, package: Package) -> Result<NegResult, String> {
    with_career(&state, |w, c, _| {
        let said = format!("Our offer: {}.", package.summary());
        let out = negotiate::send(w, c, id, package)?;
        echo(c, id, Some(said), &out);
        neg_view(w, c, id, Some(out.message))
    })
}

#[tauri::command(async)]
pub fn negotiation_sign(state: State<AppState>, id: u32) -> Result<NegResult, String> {
    with_career(&state, |w, c, _| {
        let out = negotiate::sign(w, c, id)?;
        echo(c, id, Some("We have a deal.".into()), &out);
        neg_view(w, c, id, Some(out.message))
    })
}

#[tauri::command(async)]
pub fn negotiation_withdraw(state: State<AppState>, id: u32) -> Result<NegResult, String> {
    with_career(&state, |w, c, _| {
        let out = negotiate::withdraw(c, id)?;
        echo(c, id, Some("We're going to leave it there.".into()), &out);
        neg_view(w, c, id, Some(out.message))
    })
}
