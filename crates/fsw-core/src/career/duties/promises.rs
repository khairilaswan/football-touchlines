//! The promise tracker: every promise the player has made (to players,
//! staff, agents and owners), how each is going, reminders before they
//! fall due, and picking promised players so playing-time promises hold.

use serde::Serialize;

use crate::career::{dynamics, Career};
use crate::date::Date;
use crate::model::{Id, World};
use crate::talk::comms::{CommitKind, CommitStatus};
use crate::talk::Who;

use super::{delegated, holder, holder_name, log, profile, Action, Duty, Job};

crate::knobs! {
    KNOBS in "duties.promises", group "club", section "Delegation: promises";
    /// Days before a promise falls due that the reminder comes.
    pub REMIND_DAYS: i64 = 7;
}

#[derive(Debug, Clone, Serialize)]
pub struct PromiseRow {
    pub id: u32,
    /// "player", "staff", "agent", "owner" or "other".
    pub to_kind: String,
    pub to_id: Option<Id>,
    pub to: String,
    pub text: String,
    pub made: Date,
    pub due: Option<Date>,
    /// Days left, when it has a date.
    pub days_left: Option<i64>,
    pub status: CommitStatus,
    /// "on_track", "at_risk", "due_soon" or "" for settled ones.
    pub health: String,
    pub progress: Option<String>,
    /// Team-mates who will notice if it is broken.
    pub watchers: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct PromisesView {
    pub open: Vec<PromiseRow>,
    pub settled: Vec<PromiseRow>,
    pub kept: usize,
    pub broken: usize,
    pub who: Option<String>,
    pub delegated: bool,
}

fn who_kind(w: &Who) -> (&'static str, Option<Id>) {
    match w {
        Who::Player(i) => ("player", Some(*i)),
        Who::Staff(i) => ("staff", Some(*i)),
        Who::Agent(i) => ("agent", Some(*i)),
        Who::Owner(i) => ("owner", Some(*i)),
        _ => ("other", None),
    }
}

/// Whether a playing-time promise is falling behind.
fn behind(career: &Career, player: Id) -> bool {
    let Some((apps_then, games_then)) = career.talk.promises.get(&player).copied() else { return false };
    let games = career
        .season
        .fixtures
        .iter()
        .filter(|f| f.result.is_some() && f.kind == crate::career::calendar::FixtureKind::League && (f.home == career.club_id || f.away == career.club_id))
        .count() as u16;
    let apps = career.players.get(&player).map(|s| s.apps).unwrap_or(0);
    let gone = games.saturating_sub(games_then);
    let got = apps.saturating_sub(apps_then);
    // Two games of four: behind once half the window is gone with fewer than one per two.
    gone >= 1 && u32::from(got) * 2 < u32::from(gone)
}

pub fn view(world: &World, career: &Career) -> PromisesView {
    let today = career.date;
    let cliques = dynamics::cliques(world, career);
    let mut open = Vec::new();
    let mut settled = Vec::new();
    for c in career.talk.comms.commitments.iter().rev().filter(|c| c.kind == CommitKind::Promise) {
        let (kind, id) = who_kind(&c.who);
        let days_left = c.due.map(|d| today.days_until(d));
        let is_open = c.status == CommitStatus::Open;
        let progress = match (is_open, c.who) {
            (true, Who::Player(p)) => dynamics::progress(career, p, &c.text, c.due),
            _ => None,
        };
        let health = if !is_open {
            ""
        } else if matches!(c.who, Who::Player(p) if behind(career, p)) {
            "at_risk"
        } else if days_left.is_some_and(|d| d <= REMIND_DAYS()) {
            "due_soon"
        } else {
            "on_track"
        };
        let watchers = match c.who {
            Who::Player(p) => cliques
                .iter()
                .find(|g| g.members.contains(&p))
                .map(|g| g.members.iter().filter(|m| **m != p).filter_map(|m| world.player(*m).map(|x| x.person.full_name())).take(5).collect())
                .unwrap_or_default(),
            _ => Vec::new(),
        };
        let row = PromiseRow {
            id: c.id,
            to_kind: kind.into(),
            to_id: id,
            to: c.who_name.clone(),
            text: c.text.clone(),
            made: c.made,
            due: c.due,
            days_left,
            status: c.status,
            health: health.into(),
            progress,
            watchers,
        };
        if is_open {
            open.push(row);
        } else if c.made.days_until(today) <= 365 {
            settled.push(row);
        }
    }
    open.sort_by_key(|r| (r.health != "at_risk", r.days_left.unwrap_or(999)));
    let all = career.talk.comms.commitments.iter().filter(|c| c.kind == CommitKind::Promise);
    let (kept, broken) = all.fold((0, 0), |(k, b), c| match c.status {
        CommitStatus::Kept => (k + 1, b),
        CommitStatus::Broken => (k, b + 1),
        _ => (k, b),
    });
    let d = delegated(career, Duty::Promises);
    PromisesView { open, settled, kept, broken, who: d.then(|| holder_name(world, career, holder(career, Duty::Promises))), delegated: d }
}

pub(crate) fn daily(world: &mut World, career: &mut Career) {
    if !career.seat.manager || !delegated(career, Duty::Promises) {
        return;
    }
    let today = career.date;
    let who = holder_name(world, career, holder(career, Duty::Promises));
    let open: Vec<(u32, Who, String, String, Option<Date>)> = career
        .talk
        .comms
        .commitments
        .iter()
        .filter(|c| c.kind == CommitKind::Promise && c.status == CommitStatus::Open)
        .map(|c| (c.id, c.who, c.who_name.clone(), c.text.clone(), c.due))
        .collect();
    for (id, w, name, text, due) in open {
        // A reminder a week before it falls due.
        if let Some(d) = due {
            let left = today.days_until(d);
            if (0..=REMIND_DAYS()).contains(&left) && career.duties.done.insert(format!("remind-{id}")) {
                career.message(&who, &format!("Promise to {name} due in {left} days"), format!("You promised {name}: \"{text}\". It falls due on {d}."));
                log(career, Duty::Promises, &who, format!("Reminded you of your promise to {name}."));
            }
        }
        // Playing time: put him in the side for the next match.
        let Who::Player(p) = w else { continue };
        if !profile::on(career, Duty::Promises, "start") || !behind(career, p) {
            continue;
        }
        let Some(f) = career.next_fixture().cloned().filter(|f| today.days_until(f.date) == 1) else { continue };
        if f.kind != crate::career::calendar::FixtureKind::League || !career.duties.done.insert(format!("start-{p}-{}", f.id)) {
            continue;
        }
        if !crate::career::sheets::available(career, p) {
            continue;
        }
        let job = Job::new(
            Duty::Promises,
            format!("Start {name} to keep your promise"),
            format!("You promised {name} more football and he is falling behind. He starts the next league match."),
            Action::Lineup { fixture: f.id, rest: vec![], start: vec![p], keeper: None },
        );
        // A setting on the team sheet: done now and reported, whatever the mode.
        let r = super::run(world, career, &job.action);
        let text = match r {
            Ok(t) => format!("{}. {t}", job.title),
            Err(e) => format!("Could not {}: {e}", job.title.to_lowercase()),
        };
        career.message(&who, "Keeping a promise", format!("{}\n\n{text}", job.detail));
        log(career, Duty::Promises, &who, text);
    }
}
