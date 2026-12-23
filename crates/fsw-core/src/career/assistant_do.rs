//! Assistant upgrades (U1): jobs the assistant does once the player has
//! confirmed (the game does them, never the model), answers to "why"
//! questions from the game's own records, the daily briefing, and the
//! player's assistant settings: personality, language, remembered
//! preferences and light mode.

use serde::{Deserialize, Serialize};

use super::{find_date, find_named, has, normal, short_date, slot_text, slot_word, Action, Intent, Named, Reply, Screen};
use crate::career::{agenda, dynamics, extra::preseason, market, Career};
use crate::date::Date;
use crate::model::{Id, World};
use crate::talk::{self, Who};

/// Who the assistant is: the voice of every reply and what the briefing
/// leads with.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Persona {
    /// A personal assistant: the diary, the inbox, people to call.
    #[default]
    Secretary,
    /// The number two: football-minded and frank about the squad.
    AssistantManager,
    /// The analyst: numbers first (only the game's own).
    Analyst,
}

impl Persona {
    pub fn label(self) -> &'static str {
        match self {
            Persona::Secretary => "Secretary",
            Persona::AssistantManager => "Assistant manager",
            Persona::Analyst => "Analyst",
        }
    }

    fn voice(self) -> &'static str {
        match self {
            Persona::Secretary => "You are the personal assistant: warm, quick, organised and a little dry. You lead with the diary, messages and people.",
            Persona::AssistantManager => {
                "You speak as the manager's right-hand man on the football side: frank, football-minded, talks like a coach, \
                 leads with the squad (fitness, mood, the next opponent). You still leave every decision to the manager and the staff in charge."
            }
            Persona::Analyst => {
                "You speak as the club's analyst: precise and brief, leads with form and the numbers in the facts, \
                 and never quotes a number that is not in them."
            }
        }
    }
}

/// When the assistant skips the language model for simple asks.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Light {
    /// On for PCs without room for a model on the graphics card.
    #[default]
    Auto,
    On,
    Off,
}

/// One saved line in the assistant chat, persisted inside the career save file
/// so separate saves never leak chat history into each other.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct SavedChatLine {
    pub id: u32,
    pub mine: bool,
    pub text: String,
    pub date: String,
    #[serde(default)]
    pub briefing: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ai_note: Option<String>,
}

/// The player's assistant settings and chat history, kept in the save.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Prefs {
    #[serde(default)]
    pub persona: Persona,
    /// The language replies are written in; empty = English.
    #[serde(default)]
    pub language: String,
    /// Things the player asked the assistant to remember.
    #[serde(default)]
    pub notes: Vec<String>,
    #[serde(default)]
    pub light: Light,
    /// Per-save assistant conversation history (oldest first).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub chat_log: Vec<SavedChatLine>,
}

/// Most preferences kept, and their length.
pub const MAX_NOTES: usize = 12;
pub const MAX_CHAT_LOG: usize = 80;
const NOTE_LEN: usize = 140;

/// Saves the settings, tidied, preserving the save's existing chat log.
pub fn set_prefs(career: &mut Career, mut p: Prefs) {
    let existing_log = std::mem::take(&mut career.assistant.chat_log);
    p.language = p.language.trim().chars().take(30).collect();
    p.notes = p.notes.into_iter().map(|n| n.trim().chars().take(NOTE_LEN).collect::<String>()).filter(|n| !n.is_empty()).collect();
    p.notes.dedup();
    let n = p.notes.len();
    if n > MAX_NOTES {
        p.notes.drain(0..n - MAX_NOTES);
    }
    p.chat_log = existing_log;
    career.assistant = p;
}

/// Replaces the career's saved assistant chat log (trimmed to `MAX_CHAT_LOG`).
pub fn set_chat_log(career: &mut Career, mut lines: Vec<SavedChatLine>) {
    if lines.len() > MAX_CHAT_LOG {
        let drop_n = lines.len() - MAX_CHAT_LOG;
        lines.drain(0..drop_n);
    }
    career.assistant.chat_log = lines;
}

/// Remembers a preference (the newest replaces an old one when full).
pub fn remember(career: &mut Career, note: &str) -> bool {
    let n: String = note.trim().trim_end_matches('.').chars().take(NOTE_LEN).collect();
    if n.len() < 3 || career.assistant.notes.iter().any(|x| x.eq_ignore_ascii_case(&n)) {
        return false;
    }
    career.assistant.notes.push(n);
    let len = career.assistant.notes.len();
    if len > MAX_NOTES {
        career.assistant.notes.drain(0..len - MAX_NOTES);
    }
    true
}

/// Forgets every preference that mentions `what`.
pub fn forget(career: &mut Career, what: &str) -> usize {
    let w = what.trim().to_lowercase();
    if w.len() < 3 {
        return 0;
    }
    let before = career.assistant.notes.len();
    career.assistant.notes.retain(|n| !n.to_lowercase().contains(&w) && !w.contains(&n.to_lowercase()));
    before - career.assistant.notes.len()
}

/// The persona, language and remembered preferences, for the prompt.
pub fn prompt_part(career: &Career) -> String {
    let p = &career.assistant;
    let mut s = format!("{}\n", p.persona.voice());
    let lang = p.language.trim();
    if !lang.is_empty() && !lang.eq_ignore_ascii_case("english") {
        s.push_str(&format!(
            "Always write \"reply\" in {lang}, whatever language the player uses; keep the names of people, clubs and screens as they are. Commands stay in English.\n"
        ));
    }
    if !p.notes.is_empty() {
        s.push_str(&format!("THE PLAYER ASKED YOU TO REMEMBER (follow these):\n{}\n", p.notes.iter().map(|n| format!("- {n}")).collect::<Vec<_>>().join("\n")));
    }
    s.push_str(
        "When the player tells you a lasting preference about how you should work (\"always...\", \"don't...\", \"I prefer...\", \"call me...\"), \
         set \"remember\" to it in a few words; when they ask you to drop one, set \"forget\" to a word from it. Otherwise leave both null.\n",
    );
    s
}

// ------------------------------------------------------------------ jobs done after a yes

/// Something the assistant will do once the player says yes.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "job", rename_all = "snake_case")]
pub enum Job {
    Friendly {
        opponent: Id,
        date: Date,
        home: bool,
    },
    CancelFriendly {
        fixture: u32,
    },
    Shortlist {
        player: Id,
        add: bool,
    },
    Reschedule {
        entry: u32,
        date: Date,
        slot: Option<agenda::Slot>,
    },
    CancelMeeting {
        entry: u32,
    },
    /// One of the assistant's own commands (booking a meeting, a reminder)
    /// that the model asked for.
    Run {
        command: String,
    },
}

fn confirm(text: String, job: Job) -> Reply {
    let mut r = Reply::new(Intent::Confirm, text);
    r.buttons.push(super::Button { label: "Yes, do it".into(), action: Action::Do { job } });
    r.buttons.push(super::Button { label: "No".into(), action: Action::Dismiss });
    r
}

fn club_name(world: &World, id: Id) -> String {
    world.club(id).map(|c| c.name.clone()).unwrap_or_else(|| "them".into())
}

fn words(raw: &str) -> Vec<String> {
    raw.split_whitespace().map(|w| normal(w).trim().to_string()).collect()
}

/// The date named in a request (the last one, for "move it from Monday to
/// Friday").
fn date_in(career: &Career, raw: &str) -> Option<Date> {
    let w = words(raw);
    let next = career.next_fixture().map(|f| f.date);
    // Read from the last "to"/"on" onwards first, then the whole request.
    let refs: Vec<&str> = w.iter().map(|s| s.as_str()).collect();
    if let Some(k) = refs.iter().rposition(|x| *x == "to" || *x == "until") {
        if let Some(d) = find_date(&refs[k..], career.date, next) {
            return Some(d.0);
        }
    }
    find_date(&refs, career.date, next).map(|d| d.0)
}

fn meeting_kind(t: &str) -> Option<agenda::Kind> {
    use agenda::Kind as K;
    if has(t, &[" press conference", " presser", " the press"]) {
        Some(K::PressConference)
    } else if has(t, &[" board meeting", " the board"]) {
        Some(K::BoardMeeting)
    } else if has(t, &[" team meeting", " squad meeting"]) {
        Some(K::TeamMeeting)
    } else if has(t, &[" training visit", " watch training"]) {
        Some(K::Training)
    } else if has(t, &[" staff meeting", " club meeting"]) {
        Some(K::ClubMeeting)
    } else {
        None
    }
}

/// The planned diary entry a request is about: by kind, or the next meeting.
fn planned_entry<'a>(career: &'a Career, t: &str) -> Option<&'a agenda::Entry> {
    let kind = meeting_kind(t);
    let mut v: Vec<&agenda::Entry> = career
        .agenda
        .entries
        .iter()
        .filter(|e| e.status == agenda::Status::Planned && e.date >= career.date && e.kind.meeting())
        .filter(|e| kind.is_none_or(|k| e.kind == k))
        .collect();
    v.sort_by_key(|e| (e.date, e.id));
    v.into_iter().next()
}

/// A request for one of the jobs above. With AI off the rules read it;
/// with AI on, the model's command lands here. Asks before doing anything.
pub fn jobs(world: &World, career: &Career, raw: &str, t: &str) -> Option<Reply> {
    let arrange = has(t, &[" arrange", " set up", " book", " organise", " organize", " schedule", " sort out", " get us", " find us", " play "]);
    let cancel = has(t, &[" cancel", " call off", " scrap", " drop the"]);
    // Friendlies.
    if has(t, &[" friendly", " friendlies", " warm up match", " warm-up match", " pre season match"]) {
        if cancel {
            let club = career.club_id;
            let opp = match find_named(world, career, t) {
                Some(Named::Club(id)) if id != club => Some(id),
                _ => None,
            };
            let f = preseason::friendlies(career)
                .into_iter()
                .filter(|f| f.result.is_none() && f.date > career.date)
                .find(|f| opp.is_none_or(|o| f.home == o || f.away == o))?;
            let other = if f.home == club { f.away } else { f.home };
            return Some(confirm(
                format!("Shall I call off the friendly against {} on {}?", club_name(world, other), short_date(f.date)),
                Job::CancelFriendly { fixture: f.id },
            ));
        }
        if arrange {
            let opponent = match find_named(world, career, t) {
                Some(Named::Club(id)) if id != career.club_id => id,
                _ => {
                    let ideas: Vec<String> = preseason::suggestions(world, career, 3).into_iter().map(|id| club_name(world, id)).collect();
                    let mut r = Reply::new(Intent::Confirm, "Who should we play? Name the club and a date, e.g. \"arrange a friendly against ... on 20 jul\".");
                    for (id, name) in preseason::suggestions(world, career, 3).into_iter().zip(ideas) {
                        let d = preseason::free_dates(career, 1).first().copied();
                        if let Some(d) = d {
                            r = r.button(format!("{name}, {}", short_date(d)), Action::Ask { text: format!("arrange a friendly against {name} on {d}") });
                        } else {
                            let _ = id;
                        }
                    }
                    return Some(r);
                }
            };
            let date = date_in(career, raw).or_else(|| preseason::free_dates(career, 1).first().copied())?;
            let home = !has(t, &[" away", " at their place", " at theirs", " on the road"]);
            return Some(confirm(
                format!(
                    "Shall I arrange a friendly against {} on {}, {}?",
                    club_name(world, opponent),
                    short_date(date),
                    if home { "at home" } else { "away" }
                ),
                Job::Friendly { opponent, date, home },
            ));
        }
    }
    // The transfer shortlist.
    if has(t, &[" shortlist", " short list", " watch list", " watchlist"])
        && has(t, &[" add", " put ", " stick ", " remove", " take ", " drop ", " unshortlist", " shortlist him", " shortlist her"])
        && !has(t, &[" open", " show me", " see the", " look at"])
    {
        let Some(Named::Person(Who::Player(id))) = find_named(world, career, t) else {
            return Some(Reply::new(Intent::Confirm, "Which player? Give me his full name."));
        };
        let on = career.market.shortlist.contains(&id);
        let remove = has(t, &[" remove", " take off", " take him off", " drop ", " unshortlist", " off the", " off my"]);
        let name = talk::name(world, career, Who::Player(id));
        if remove != on {
            return Some(Reply::new(
                Intent::Confirm,
                if on { format!("{name} is already on the shortlist.") } else { format!("{name} isn't on the shortlist.") },
            ));
        }
        return Some(confirm(
            if remove { format!("Shall I take {name} off the shortlist?") } else { format!("Shall I add {name} to the shortlist?") },
            Job::Shortlist { player: id, add: !remove },
        ));
    }
    // Moving or calling off a meeting in the diary.
    let moving = has(t, &[" reschedule", " move the", " move my", " move our", " push back", " bring forward", " postpone", " put back"]);
    let meetingish = has(t, &[" meeting", " press conference", " presser", " training visit", " appointment"]);
    if (moving || cancel) && meetingish {
        let Some(e) = planned_entry(career, t) else {
            return Some(Reply::new(Intent::Confirm, "There's no meeting like that in the diary."));
        };
        let what = e.kind.title().to_lowercase();
        if cancel && !moving {
            return Some(confirm(format!("Shall I call off the {what} on {}?", short_date(e.date)), Job::CancelMeeting { entry: e.id }));
        }
        let Some(date) = date_in(career, raw).filter(|d| *d != e.date || slot_word(t).is_some()) else {
            return Some(Reply::new(Intent::Confirm, format!("When should the {what} on {} move to?", short_date(e.date))));
        };
        let slot = slot_word(t);
        return Some(confirm(
            format!(
                "Shall I move the {what} from {} to {}{}?",
                short_date(e.date),
                short_date(date),
                slot.map(|s| format!(" {}", slot_text(s))).unwrap_or_default()
            ),
            Job::Reschedule { entry: e.id, date, slot },
        ));
    }
    None
}

/// Does a confirmed job. The game checks everything again, since the diary
/// may have changed since the question.
pub fn perform(world: &World, career: &mut Career, job: Job, screens: &[Screen]) -> Reply {
    let done = |text: String| {
        let mut r = Reply::new(Intent::Remind, text);
        r.changed = true;
        r
    };
    let failed = |e: String| Reply::new(Intent::Remind, format!("I couldn't do that: {}", e.trim_end_matches('.').to_string() + "."));
    match job {
        Job::Friendly { opponent, date, home } => match preseason::arrange(world, career, opponent, date, home) {
            Ok(t) => done(t),
            Err(e) => failed(e),
        },
        Job::CancelFriendly { fixture } => match preseason::cancel(career, fixture) {
            Ok(t) => done(t),
            Err(e) => failed(e),
        },
        Job::Shortlist { player, add } => {
            let on = career.market.shortlist.contains(&player);
            if on != add {
                if let Err(e) = market::toggle_shortlist(world, career, player) {
                    return failed(e);
                }
            }
            let name = talk::name(world, career, Who::Player(player));
            done(if add { format!("{name} is on the shortlist.") } else { format!("{name} is off the shortlist.") })
        }
        Job::CancelMeeting { entry } => match agenda::cancel(world, career, entry) {
            Ok(t) => done(t),
            Err(e) => failed(e),
        },
        Job::Reschedule { entry, date, slot } => {
            let Some(e) = career.agenda.entries.iter().find(|x| x.id == entry && x.status == agenda::Status::Planned).cloned() else {
                return failed("that meeting is no longer in the diary".into());
            };
            let slots: Vec<agenda::Slot> = match slot {
                Some(s) => vec![s],
                None => std::iter::once(e.slot).chain(agenda::Slot::ALL.iter().copied().filter(|s| *s != e.slot)).collect(),
            };
            let Some(slot) = slots.into_iter().find(|s| agenda::check(career, date, *s, e.kind, e.urgent).is_ok()) else {
                let why = agenda::check(career, date, slot.unwrap_or(e.slot), e.kind, e.urgent).err().unwrap_or_default();
                return failed(format!("{} is not free ({why})", short_date(date)));
            };
            let b = agenda::Booking {
                kind: e.kind,
                date,
                slot,
                invitees: (!e.invitees.is_empty()).then(|| e.invitees.clone()),
                urgent: e.urgent,
                auto: e.auto,
                club: e.club,
                minute: None,
                now: false,
            };
            // Book the new time first, then call off the old one.
            match agenda::book(world, career, b) {
                Ok(_) => {
                    let _ = agenda::cancel(world, career, entry);
                    done(format!("Moved: the {} is now {} {}.", e.kind.title().to_lowercase(), short_date(date), slot_text(slot)))
                }
                Err(err) => failed(err),
            }
        }
        Job::Run { command } => super::handle(world, career, &command, screens),
    }
}

/// Whether a command from the model changes the career (and so needs a yes).
pub fn needs_yes(cmd: &str) -> bool {
    let t = normal(cmd);
    // A reminder is only a note in the player's own diary, so it needs no yes.
    has(&t, &[" arrange", " book", " schedule"]) && has(&t, &[" meeting", " press conference", " training visit", " appointment"])
}

// ------------------------------------------------------------------ why

/// What the game knows that answers "why": the last match, a named player's
/// happiness and the squad's dynamics. Only the game's own records.
pub fn why_facts(world: &World, career: &Career, text: &str) -> Vec<String> {
    let t = normal(text);
    let mut out = Vec::new();
    let about_match = has(&t, &[" why", " match", " game", " result", " lost", " won", " draw", " drew", " beat", " played", " performance", " report", " xg"]);
    if about_match {
        if let Some(line) = last_match_line(world, career) {
            out.push(line);
        }
    }
    let feelings = has(&t, &[" why", " happy", " unhappy", " upset", " mood", " morale", " feel", " moan", " sulk", " dynamics", " dressing room", " squad"]);
    if feelings {
        let v = dynamics::view(world, career);
        if v.available {
            out.push(format!(
                "- Squad dynamics: overall mood {} ({}), cohesion {}, {} groups, {} open promises, {} players waiting for a word.",
                v.mood_word.to_lowercase(),
                v.happiness,
                v.cohesion_word.to_lowercase(),
                v.cliques.len(),
                v.promises.len(),
                v.asking.len()
            ));
            let named: Vec<Id> = match find_named(world, career, &t) {
                Some(Named::Person(Who::Player(id))) => vec![id],
                _ => Vec::new(),
            };
            let mut shown = 0;
            for p in &v.players {
                let wanted = named.contains(&p.id) || (named.is_empty() && p.happiness <= -25 && shown < 3);
                if !wanted {
                    continue;
                }
                shown += 1;
                let mut f = p.factors.clone();
                f.sort_by_key(|x| -x.value.abs());
                let reasons: Vec<String> = f
                    .iter()
                    .filter(|x| x.value != 0)
                    .take(4)
                    .map(|x| format!("{} ({:+}{})", x.label, x.value, if x.note.is_empty() { String::new() } else { format!(": {}", x.note) }))
                    .collect();
                out.push(format!(
                    "- {} is {} (happiness {}, heading {}). Reasons: {}.",
                    p.name,
                    p.mood_word.to_lowercase(),
                    p.happiness,
                    p.heading,
                    if reasons.is_empty() { "nothing stands out".to_string() } else { reasons.join("; ") }
                ));
            }
        }
    }
    out
}

/// The last match in one line, from the match report.
fn last_match_line(world: &World, career: &Career) -> Option<String> {
    let club = career.club_id;
    if let Some(m) = career.last_match.as_ref().filter(|m| m.fixture.home == club || m.fixture.away == club) {
        let side = usize::from(m.fixture.away == club);
        let o = &m.outcome;
        let (gf, ga) = if side == 0 { (o.home_goals, o.away_goals) } else { (o.away_goals, o.home_goals) };
        let opp = if side == 0 { &m.away.name } else { &m.home.name };
        let (us, them) = (&o.stats[side], &o.stats[1 - side]);
        let mut mine: Vec<_> = o.players.iter().filter(|p| usize::from(p.team) == side && p.minutes > 0).collect();
        mine.sort_by(|a, b| b.rating.total_cmp(&a.rating));
        let name = |id: Id| talk::name(world, career, Who::Player(id));
        let best = mine.first().map(|p| format!("{} {:.1}", name(p.id), p.rating)).unwrap_or_default();
        let worst = mine.last().map(|p| format!("{} {:.1}", name(p.id), p.rating)).unwrap_or_default();
        let scorers: Vec<String> = o
            .events
            .iter()
            .filter_map(|e| match &e.kind {
                crate::matchsim::EventKind::Goal { scorer, own_goal, .. } => {
                    Some(format!("{} {}'{}", name(*scorer), e.minute, if *own_goal { " (og)" } else { "" }))
                }
                _ => None,
            })
            .collect();
        return Some(format!(
            "- Last match report: {gf}-{ga} against {opp}. Possession {:.0}%-{:.0}%, shots {}-{} (on target {}-{}), xG {:.1}-{:.1}, corners {}-{}, fouls {}-{}, cards {}-{}. Goals: {}. Best rated {best}; lowest {worst}.",
            us.possession * if us.possession <= 1.0 { 100.0 } else { 1.0 },
            them.possession * if them.possession <= 1.0 { 100.0 } else { 1.0 },
            us.shots,
            them.shots,
            us.on_target,
            them.on_target,
            us.xg,
            them.xg,
            us.corners,
            them.corners,
            us.fouls,
            them.fouls,
            us.yellow + us.red,
            them.yellow + them.red,
            if scorers.is_empty() { "none".to_string() } else { scorers.join(", ") },
        ));
    }
    let f = career.season.fixtures.iter().filter(|f| f.result.is_some() && (f.home == club || f.away == club)).max_by_key(|f| (f.date, f.id))?;
    let r = f.result.as_ref()?;
    let home = f.home == club;
    let (gf, ga) = if home { (r.home_goals, r.away_goals) } else { (r.away_goals, r.home_goals) };
    Some(format!(
        "- Last match: {gf}-{ga} against {} on {} (the full report is in Matches).",
        club_name(world, if home { f.away } else { f.home }),
        short_date(f.date)
    ))
}

/// "Why..." with AI off: the game's own reasons, plainly.
pub fn why(world: &World, career: &Career, t: &str) -> Option<Reply> {
    if !t.trim_start().starts_with("why") && !has(t, &[" why "]) {
        return None;
    }
    // "Why has our match moved?" is about TV picks: the status answer has it.
    if has(t, &[" moved for tv", " tv pick", " on tv", " fixture moved", " match moved", " game moved", " kick-off time", " kick off time", " kickoff time"]) {
        return None;
    }
    let facts = why_facts(world, career, t);
    if facts.is_empty() {
        return None;
    }
    Some(Reply::new(Intent::Status, facts.into_iter().map(|f| f.trim_start_matches("- ").to_string()).collect::<Vec<_>>().join("\n")))
}

// ------------------------------------------------------------------ the daily briefing

/// What the daily briefing covers, from the game, in the persona's order.
pub fn briefing_facts(world: &World, career: &Career) -> Vec<String> {
    let h = super::view::header(world, career);
    let mut diary = Vec::new();
    let mut squad = Vec::new();
    let mut numbers = Vec::new();
    if h.match_today {
        diary.push("It's match day.".to_string());
    } else if let Some(f) = career.next_fixture() {
        let line = crate::talk::events::fixture_line(world, f);
        diary.push(format!("Next match: {} in {} days.", line.trim_start_matches("Next: ").trim_end_matches('.'), career.date.days_until(f.date)));
    }
    let today: Vec<String> = career
        .agenda
        .entries
        .iter()
        .filter(|e| e.date == career.date && e.status == agenda::Status::Planned)
        .map(|e| format!("{} ({})", e.kind.title(), agenda::clock(e.start())))
        .collect();
    if !today.is_empty() {
        diary.push(format!("Today: {}.", today.join(", ")));
    }
    let notes = career.diary.reminders.iter().filter(|r| r.date == career.date).count();
    if notes > 0 {
        diary.push(format!("{notes} {} in your diary today.", if notes == 1 { "note" } else { "notes" }));
    }
    if h.unread > 0 {
        diary.push(format!("{} unread {}.", h.unread, if h.unread == 1 { "message" } else { "messages" }));
    }
    if h.press_due {
        diary.push("The press are waiting.".into());
    }
    if h.bids_waiting > 0 {
        diary.push(format!("{} {} waiting for an answer.", h.bids_waiting, if h.bids_waiting == 1 { "bid" } else { "bids" }));
    }
    let out: Vec<String> = world
        .squad(career.club_id)
        .filter_map(|p| {
            let s = career.players.get(&p.id)?;
            (s.injury_days > 0).then(|| format!("{} ({} days)", p.person.full_name(), s.injury_days))
        })
        .take(4)
        .collect();
    if !out.is_empty() {
        squad.push(format!("Injured: {}.", out.join(", ")));
    }
    let v = dynamics::view(world, career);
    if v.available {
        let low: Vec<String> = v.players.iter().filter(|p| p.happiness <= -30).take(3).map(|p| p.name.clone()).collect();
        if !low.is_empty() {
            squad.push(format!("Unhappy: {}.", low.join(", ")));
        }
        if !v.asking.is_empty() {
            squad.push(format!("{} {} asked for a word.", v.asking.len(), if v.asking.len() == 1 { "player has" } else { "players have" }));
        }
    }
    let form: Vec<char> = {
        let club = career.club_id;
        let mut played: Vec<_> = career.season.fixtures.iter().filter(|f| f.result.is_some() && (f.home == club || f.away == club)).collect();
        played.sort_by_key(|f| (f.date, f.id));
        played
            .iter()
            .rev()
            .take(5)
            .rev()
            .filter_map(|f| {
                let r = f.result.as_ref()?;
                let (gf, ga) = if f.home == club { (r.home_goals, r.away_goals) } else { (r.away_goals, r.home_goals) };
                Some(match gf.cmp(&ga) {
                    std::cmp::Ordering::Greater => 'W',
                    std::cmp::Ordering::Less => 'L',
                    _ => 'D',
                })
            })
            .collect()
    };
    if !form.is_empty() {
        numbers.push(format!("Form: {}.", form.iter().collect::<String>()));
    }
    if let Some(p) = h.position.filter(|_| h.played > 0) {
        numbers.push(format!(
            "{} in the {} on {} points (the board expects {}).",
            super::ordinal(p as u32),
            h.competition,
            h.points,
            super::ordinal(h.expected_position as u32)
        ));
    }
    if h.board_confidence < 45.0 {
        numbers.push(format!("Board confidence is down to {}%.", h.board_confidence.round()));
    }
    let order: [Vec<String>; 3] = match career.assistant.persona {
        Persona::Secretary => [diary, squad, numbers],
        Persona::AssistantManager => [squad, diary, numbers],
        Persona::Analyst => [numbers, squad, diary],
    };
    order.into_iter().flatten().collect()
}

/// The briefing in the game's own words (AI off, or the model fails).
pub fn briefing_text(career: &Career, facts: &[String]) -> String {
    let hello = match career.assistant.persona {
        Persona::Secretary => "Good morning.",
        Persona::AssistantManager => "Morning, boss.",
        Persona::Analyst => "Morning. The numbers:",
    };
    if facts.is_empty() {
        format!("{hello} Nothing urgent for {}. Ask me if you need anything.", short_date(career.date))
    } else {
        format!("{hello} {}", facts.join(" "))
    }
}

/// The prompt for the model to give the briefing in the persona's voice.
pub fn briefing_prompt(world: &World, career: &Career, facts: &[String]) -> (String, String) {
    let me = talk::user_title(world, career);
    let system = format!(
        "You are the assistant to {me} in a football management game.\n{}\
         Give the morning briefing in two to five short sentences, most important first, from these facts only. Never add a number, name or event that is not in them.\n\
         FACTS:\n{}\n{}\nAnswer with JSON only: {{\"reply\": \"...\", \"command\": null}}.",
        prompt_part(career),
        facts.iter().map(|f| format!("- {f}")).collect::<Vec<_>>().join("\n"),
        talk::grounding::rule()
    );
    (system, "Brief me for today.".into())
}

// ------------------------------------------------------------------ light mode

/// A simple ask the rules can answer at once without the model (light
/// mode): opening a screen, saving, continuing, the news, the diary, a
/// reminder. `None` for anything chatty or unclear.
pub fn quick(world: &World, career: &mut Career, text: &str, screens: &[Screen]) -> Option<Reply> {
    let t = normal(text);
    if t.split_whitespace().count() > 12 || t.contains('?') && has(&t, &[" why", " how come", " what do you think", " should "]) {
        return None;
    }
    let r = super::handle(world, career, text, screens);
    matches!(r.intent, Intent::Open | Intent::Save | Intent::Continue | Intent::News | Intent::Inbox | Intent::Agenda | Intent::Remind | Intent::Confirm)
        .then_some(r)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notes_are_capped_and_forgotten() {
        let mut c = Prefs::default();
        for i in 0..20 {
            c.notes.push(format!("note number {i}"));
        }
        assert!(c.notes.len() > MAX_NOTES);
        assert!(needs_yes("arrange a team meeting tomorrow"));
        assert!(!needs_yes("remind me tomorrow to call him"));
        assert!(!needs_yes("open tactics"));
    }
}
