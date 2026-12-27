//! One inbox for everything that needs the player: messages, decisions that
//! wait for an answer, and deadlines coming up. Messages are stored in
//! `Career.inbox`; decisions and deadlines are worked out fresh from the
//! market, sponsors, staff proposals, promises and the calendar, so they leave
//! the inbox on their own once they are dealt with.

use serde::{Deserialize, Serialize};

use super::schedule::{self, EventKind};
use super::{market, Career};
use crate::date::Date;
use crate::model::World;

crate::knobs! {
    KNOBS in "inbox", group "club", section "Inbox";
    /// How far ahead deadlines are listed.
    pub DEADLINE_DAYS: i64 = 14;
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    // In the order they are listed.
    Decision,
    Deadline,
    Message,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "snake_case")]
pub enum Category {
    Board,
    Staff,
    Squad,
    Transfers,
    Scouting,
    Money,
    Media,
    Matches,
    Diary,
    Other,
}

impl Category {
    pub const ALL: [Category; 10] = [
        Category::Board,
        Category::Staff,
        Category::Squad,
        Category::Transfers,
        Category::Scouting,
        Category::Money,
        Category::Media,
        Category::Matches,
        Category::Diary,
        Category::Other,
    ];

    pub fn title(self) -> &'static str {
        match self {
            Category::Board => "Board",
            Category::Staff => "Staff",
            Category::Squad => "Squad and medical",
            Category::Transfers => "Transfers and contracts",
            Category::Scouting => "Scouting",
            Category::Money => "Money and sponsors",
            Category::Media => "Media",
            Category::Matches => "Matches and competitions",
            Category::Diary => "Diary and meetings",
            Category::Other => "Other",
        }
    }

    /// The screen where this kind of thing is dealt with.
    fn screen(self) -> Option<&'static str> {
        Some(match self {
            Category::Board | Category::Money => "club",
            Category::Staff => "staff",
            Category::Squad => "squad",
            Category::Transfers => "transfers",
            Category::Scouting => "recruitment",
            Category::Media => "news",
            Category::Matches => "fixtures",
            Category::Diary => "schedule",
            Category::Other => return None,
        })
    }
}

/// Sorts a stored message into a category from who sent it and what it is about.
pub fn classify(from: &str, subject: &str) -> Category {
    let f = from.to_lowercase();
    let s = subject.to_lowercase();
    let has = |text: &str, words: &[&str]| words.iter().any(|w| text.contains(w));
    if has(&s, &["bid for", "contract", "loan", "option taken", "transfer", "signed", "terms", "fee paid", "renew"]) {
        return Category::Transfers;
    }
    if has(&s, &["injur", "medical", "recovery"]) || has(&f, &["medical", "physio"]) {
        return Category::Squad;
    }
    if has(&f, &["scout"]) || has(&s, &["scouting", "report:", "reports", "tips"]) {
        return Category::Scouting;
    }
    if has(&f, &["commercial"]) || has(&s, &["sponsor", "ticket", "budget", "bonus"]) {
        return Category::Money;
    }
    if has(&f, &["board", "season review", "owner"]) {
        return Category::Board;
    }
    if has(&f, &["press", "editor", "notebook"]) || has(&s, &["papers", "story", "scoop", "interview"]) {
        return Category::Media;
    }
    if has(&f, &["diary", "calendar"]) || has(&s, &["meeting", "reminder", "can we talk"]) {
        return Category::Diary;
    }
    if has(&f, &["competitions", "league office"]) || has(&s, &["draw", "of the month", "fixture"]) {
        return Category::Matches;
    }
    if has(&f, &["youth", "secretary", "director", "assistant", "coach", "manager", "agency"]) || has(&s, &["staff", "retire", "squad", "intake"]) {
        return Category::Staff;
    }
    Category::Other
}

#[derive(Debug, Clone, Serialize)]
pub struct Item {
    /// Unique within the view: "m12", "bid4", "sponsor2", "event-2026-08-31-3".
    pub key: String,
    pub kind: Kind,
    pub category: Category,
    pub date: Date,
    /// When it has to be dealt with, if there is a date.
    pub due: Option<Date>,
    /// Days from today until `due`.
    pub days_left: Option<i64>,
    pub from: String,
    pub subject: String,
    pub body: String,
    pub read: bool,
    pub flagged: bool,
    pub archived: bool,
    /// Needs the player today or tomorrow.
    pub urgent: bool,
    /// The career screen to open to deal with it.
    pub screen: Option<String>,
    /// The button text for that screen.
    pub action: Option<String>,
    /// For stored messages: the id to mark read, flag or archive.
    pub message_id: Option<u32>,
    /// Optional subject player id (e.g. for scouting reports and references).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub player_id: Option<crate::model::Id>,
}

#[derive(Debug, Clone, Serialize)]
pub struct CategoryCount {
    pub category: Category,
    pub title: String,
    pub count: usize,
}

#[derive(Debug, Clone, Serialize)]
pub struct InboxView {
    pub today: Date,
    pub items: Vec<Item>,
    pub unread: usize,
    pub decisions: usize,
    pub deadlines: usize,
    pub flagged: usize,
    pub archived: usize,
    /// Categories that have at least one item, for the filter.
    pub categories: Vec<CategoryCount>,
}

fn club(world: &World, id: Option<crate::model::Id>) -> String {
    id.and_then(|i| world.club(i)).map(|c| c.name.clone()).unwrap_or_else(|| "a club".into())
}

#[allow(clippy::too_many_arguments)]
fn item(key: String, kind: Kind, category: Category, date: Date, due: Option<Date>, from: String, subject: String, body: String, today: Date) -> Item {
    let days_left = due.map(|d| today.days_until(d));
    Item {
        key,
        kind,
        category,
        date,
        due,
        days_left,
        from,
        subject,
        body,
        read: true,
        flagged: false,
        archived: false,
        urgent: days_left.is_some_and(|d| d <= 1),
        screen: category.screen().map(String::from),
        action: None,
        message_id: None,
        player_id: None,
    }
}

fn resolve_scout_report_player_id(world: &World, career: &Career, subject: &str, category: Category) -> Option<crate::model::Id> {
    let raw = subject
        .strip_prefix("Report: ")
        .or_else(|| subject.strip_prefix("References: "))?
        .trim();
    if raw.is_empty() {
        return None;
    }
    if category != Category::Scouting && !subject.starts_with("References: ") {
        return None;
    }
    // Prefer players already tracked by our scouting department to disambiguate common names.
    for id in career
        .scouting
        .opinions
        .iter()
        .rev()
        .map(|o| o.player)
        .chain(career.recruit.reports.iter().rev().map(|r| r.player_id))
        .chain(career.market.scouting.iter().rev().map(|r| r.player_id))
    {
        if world.player(id).is_some_and(|p| p.person.full_name().eq_ignore_ascii_case(raw)) {
            return Some(id);
        }
    }
    world
        .players
        .iter()
        .find(|p| p.person.full_name().eq_ignore_ascii_case(raw))
        .map(|p| p.id)
}

fn with_action(mut it: Item, screen: &str, action: &str) -> Item {
    it.screen = Some(screen.into());
    it.action = Some(action.into());
    it
}

/// Everything waiting for an answer from the player.
pub fn decisions(world: &World, career: &Career) -> Vec<Item> {
    let today = career.date;
    let mut out = Vec::new();
    if career.sacked {
        return out;
    }
    let me = career.club_id;
    let window = market::window_closes(today);
    for d in career.market.deals.iter().filter(|d| d.open()) {
        let fee = market::money(d.offer.fee);
        match d.stage {
            market::Stage::AwaitingUser if d.from == Some(me) => {
                let body = format!(
                    "{} have bid {fee} for {}. {}\n\nAccept, refuse or ask for more on the Transfers screen.",
                    club(world, Some(d.to)),
                    d.player_name,
                    d.note
                );
                out.push(with_action(
                    item(
                        format!("bid{}", d.id),
                        Kind::Decision,
                        Category::Transfers,
                        d.updated,
                        window,
                        club(world, Some(d.to)),
                        format!("Bid for {}", d.player_name),
                        body,
                        today,
                    ),
                    "transfers",
                    "Answer the bid",
                ));
            }
            market::Stage::ClubTalks if d.to == me && d.counter.is_some() => {
                let ask = d.counter.as_ref().map(|c| market::money(c.fee)).unwrap_or_default();
                let body = format!("{} want {ask} for {} (you offered {fee}). {}", club(world, d.from), d.player_name, d.note);
                out.push(with_action(
                    item(
                        format!("counter{}", d.id),
                        Kind::Decision,
                        Category::Transfers,
                        d.updated,
                        window,
                        club(world, d.from),
                        format!("Counter-offer for {}", d.player_name),
                        body,
                        today,
                    ),
                    "transfers",
                    "Answer the counter-offer",
                ));
            }
            market::Stage::PersonalTerms if d.to == me && career.seat.trades() => {
                let body = format!("The fee for {} is agreed. Offer the player a contract to finish the deal. {}", d.player_name, d.note);
                out.push(with_action(
                    item(
                        format!("terms{}", d.id),
                        Kind::Decision,
                        Category::Transfers,
                        d.updated,
                        window,
                        d.player_name.clone(),
                        format!("Agree terms with {}", d.player_name),
                        body,
                        today,
                    ),
                    "transfers",
                    "Offer a contract",
                ));
            }
            _ => {}
        }
    }
    for o in super::roles::view::role_view(world, career).offers {
        let body = format!("{} offer {} a contract: {} a week for {} years. {}", o.club, o.player, market::money(o.wage), o.years, o.note);
        out.push(with_action(
            item(
                format!("role{}", o.deal_id),
                Kind::Decision,
                Category::Transfers,
                today,
                window,
                o.club.clone(),
                format!("Contract offer for {}", o.player),
                body,
                today,
            ),
            "job",
            "Open My job",
        ));
    }
    if career.seat.owner {
        for o in &career.commercial.offers {
            let body = format!("A {} offer worth {} a year for {} seasons. {}", o.slot.title().to_lowercase(), market::money(o.annual), o.years, o.note);
            out.push(with_action(
                item(
                    format!("sponsor{}", o.id),
                    Kind::Decision,
                    Category::Money,
                    o.made,
                    Some(o.expires),
                    "Commercial department".into(),
                    format!("Sponsor offer: {}", o.slot.title()),
                    body,
                    today,
                ),
                "club",
                "See the offer",
            ));
        }
    }
    for p in super::duties::view(world, career).proposals {
        let due = Some(today.add_days(p.days_left));
        out.push(with_action(
            item(
                format!("duty{}", p.id),
                Kind::Decision,
                Category::Staff,
                p.date,
                due,
                p.from.clone(),
                format!("For your approval: {}", p.title),
                p.detail.clone(),
                today,
            ),
            "staff",
            "Approve or turn down",
        ));
    }
    for sit in &career.facilities.situations {
        out.push(with_action(
            item(
                format!("facility{}", sit.id),
                Kind::Decision,
                Category::Staff,
                sit.date,
                Some(sit.expires),
                sit.from.clone(),
                format!("Facilities: {}", sit.title),
                format!("{}\n\nFix it properly, patch it up or leave it on the Facilities screen.", sit.text),
                today,
            ),
            "facilities",
            "Deal with it",
        ));
    }
    if let Some(fid) = career.talk.press_due {
        let f = career.season.fixtures.iter().find(|x| x.id == fid);
        if career.seat.manager
            && !super::duties::delegated(career, super::duties::Duty::PressConferences)
            && f.is_some_and(|x| x.date == today)
        {
            let opp = f
                .map(|x| if x.home == career.club_id { x.away } else { x.home })
                .and_then(|id| world.club(id))
                .map(|c| c.short_name.clone())
                .unwrap_or_else(|| "the last match".into());
            out.push(with_action(
                item(
                    "press".into(),
                    Kind::Decision,
                    Category::Media,
                    today,
                    Some(today),
                    "Press office".into(),
                    format!("Post-match press conference — vs {opp}"),
                    format!("Reporters are waiting in the press room after the {opp} match. What you say reaches the dressing room and the board. Leaving without answering expires at midnight."),
                    today,
                ),
                "home",
                "Face the press",
            ));
        }
    }
    out
}

/// Dates coming up in the next two weeks that the player should know about.
pub fn deadlines(world: &World, career: &Career) -> Vec<Item> {
    let today = career.date;
    let mut out = Vec::new();
    let to = today.add_days(DEADLINE_DAYS());
    let include_routine = career.agenda.inbox_reminders;
    for (i, e) in schedule::events(world, career, today, to).into_iter().enumerate() {
        // Routine diary/meeting/scouting/match reminders are off by default so Inbox stays focused on
        // true deadlines (transfers, windows, contracts, board, money, press, cups, promises).
        if !include_routine
            && matches!(
                e.kind,
                EventKind::Reminder | EventKind::Meeting | EventKind::Plan | EventKind::Scouting | EventKind::Match
            )
        {
            continue;
        }
        let category = match e.kind {
            EventKind::Match | EventKind::Cup | EventKind::Season | EventKind::Award => Category::Matches,
            EventKind::Press => Category::Media,
            EventKind::Board => Category::Board,
            EventKind::Window | EventKind::Contract | EventKind::Transfer => Category::Transfers,
            EventKind::Payment | EventKind::Sponsor => Category::Money,
            EventKind::Scouting => Category::Scouting,
            EventKind::Reminder | EventKind::Meeting | EventKind::Plan => Category::Diary,
            EventKind::Birthday => continue,
        };
        // Results already in are history, not deadlines.
        if e.fixture.as_ref().is_some_and(|f| f.home_goals.is_some()) {
            continue;
        }
        let from = if e.mine { "Your diary" } else { "Club calendar" };
        let mut it = item(format!("event{}-{i}", e.date), Kind::Deadline, category, today, Some(e.date), from.into(), e.title.clone(), e.detail.clone(), today);
        if e.kind == EventKind::Match {
            it = with_action(it, "fixtures", "See fixtures");
        } else if matches!(e.kind, EventKind::Meeting | EventKind::Plan | EventKind::Reminder) {
            it = with_action(it, "schedule", "Open Schedule");
        } else {
            it = with_action(it, "calendar", "Open Calendar");
        }
        out.push(it);
    }
    for c in career.talk.comms.commitments.iter().filter(|c| c.status == crate::talk::comms::CommitStatus::Open) {
        let Some(due) = c.due else { continue };
        if due > to {
            continue;
        }
        let body = format!("You promised {}: {}. Keep it before the date or they will remember.", c.who_name, c.text);
        out.push(with_action(
            item(
                format!("promise{}", c.id),
                Kind::Deadline,
                Category::Squad,
                c.made,
                Some(due),
                c.who_name.clone(),
                format!("Promise to {}", c.who_name),
                body,
                today,
            ),
            "contacts",
            "Open Contacts",
        ));
    }
    out
}

/// The whole inbox, newest and most urgent first. Flagged messages come
/// first, then decisions, then deadlines by date, then messages by date.
pub fn view(world: &World, career: &Career) -> InboxView {
    let today = career.date;
    let mut items = decisions(world, career);
    items.extend(deadlines(world, career));
    for m in career.inbox.iter().rev() {
        let category = classify(&m.from, &m.subject);
        let mut it = item(format!("m{}", m.id), Kind::Message, category, m.date, None, m.from.clone(), m.subject.clone(), m.body.clone(), today);
        it.read = m.read;
        it.flagged = m.flagged;
        it.archived = m.archived;
        it.urgent = false;
        it.message_id = Some(m.id);
        it.player_id = resolve_scout_report_player_id(world, career, &m.subject, category);
        items.push(it);
    }
    // Priority order: Flagged -> Open Decisions -> Urgent deadlines (today/tomorrow)
    // -> Unread messages (newest first) -> Upcoming deadlines -> Read messages (newest first).
    // This keeps new scout reports and unread mail visible at the top of Everything
    // instead of burying them underneath two weeks of routine calendar deadlines.
    items.sort_by(|a, b| {
        let bucket = |i: &Item| -> u8 {
            if i.flagged {
                0
            } else {
                match i.kind {
                    Kind::Decision => 1,
                    Kind::Deadline if i.urgent => 2,
                    Kind::Message if !i.read => 3,
                    Kind::Deadline => 4,
                    Kind::Message => 5,
                }
            }
        };
        bucket(a).cmp(&bucket(b)).then_with(|| match a.kind {
            Kind::Message => b.date.cmp(&a.date).then_with(|| b.message_id.cmp(&a.message_id)),
            _ => a.due.cmp(&b.due),
        })
    });
    let live: Vec<&Item> = items.iter().filter(|i| !i.archived).collect();
    let categories = Category::ALL
        .iter()
        .map(|c| CategoryCount { category: *c, title: c.title().into(), count: live.iter().filter(|i| i.category == *c).count() })
        .filter(|c| c.count > 0)
        .collect();
    InboxView {
        today,
        unread: live.iter().filter(|i| !i.read).count(),
        decisions: live.iter().filter(|i| i.kind == Kind::Decision).count(),
        deadlines: live.iter().filter(|i| i.kind == Kind::Deadline).count(),
        flagged: live.iter().filter(|i| i.flagged).count(),
        archived: items.iter().filter(|i| i.archived).count(),
        categories,
        items,
    }
}

/// What the player can do to a stored message.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Change {
    Read {
        id: u32,
        read: bool,
    },
    Flag {
        id: u32,
        flagged: bool,
    },
    Archive {
        id: u32,
        archived: bool,
    },
    /// Marks every message read.
    ReadAll,
    /// Files every read message that is not flagged.
    ArchiveRead,
    /// Sends the assistant manager to handle the waiting press conference (U7.6 Slide 1).
    SendAssistantPress,
}

pub fn apply(career: &mut Career, change: Change) -> Result<(), String> {
    let find = |career: &mut Career, id: u32| -> Result<usize, String> {
        career.inbox.iter().position(|m| m.id == id).ok_or_else(|| "That message is gone.".to_string())
    };
    match change {
        Change::Read { id, read } => {
            let i = find(career, id)?;
            career.inbox[i].read = read;
        }
        Change::Flag { id, flagged } => {
            let i = find(career, id)?;
            career.inbox[i].flagged = flagged;
            if flagged {
                career.inbox[i].archived = false;
            }
        }
        Change::Archive { id, archived } => {
            let i = find(career, id)?;
            career.inbox[i].archived = archived;
            if archived {
                career.inbox[i].read = true;
                career.inbox[i].flagged = false;
            }
        }
        Change::ReadAll => career.inbox.iter_mut().for_each(|m| m.read = true),
        Change::ArchiveRead => career.inbox.iter_mut().filter(|m| m.read && !m.flagged).for_each(|m| m.archived = true),
        Change::SendAssistantPress => {
            if let Some(fid) = career.talk.press_due.take() {
                super::agenda::clear_post_match_press(career, fid);
                career.message(
                    "Assistant manager",
                    "Press conference handled",
                    "I stepped in with the press for you and kept everything calm and on message.".into(),
                );
            }
        }
    }
    Ok(())
}

/// Decisions waiting, for the menu badge.
pub fn waiting(world: &World, career: &Career) -> usize {
    decisions(world, career).len()
}
