//! The player's own money: what a manager earns and spends as a person,
//! apart from the club's accounts.
//!
//! Pay is settled every week and whenever the job or the wage changes, so a
//! rise never touches pay already earned and nobody is paid out of work. An
//! owner pays from the private wealth that also funds the club.

use std::borrow::Cow;

use serde::{Deserialize, Serialize};

use super::{market, Career};
use crate::date::Date;
use crate::model::{Id, World};

/// Most lines kept (old ones are dropped; the balance stays right).
const KEEP_ENTRIES: usize = 200;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    /// What the wallet held when it was opened.
    Opening,
    /// Wages from one club, one line a month.
    Wages,
    Spent,
    /// Money back, for something the player sold.
    Received,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Entry {
    pub date: Date,
    pub kind: Kind,
    /// Negative for money spent.
    pub amount: i64,
    /// The club that paid, for wages.
    #[serde(default)]
    pub club: Option<Id>,
    /// What the money went on, or what it came from.
    #[serde(default)]
    pub text: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Wallet {
    pub savings: i64,
    /// Wages are paid up to and including this day.
    pub paid_to: Date,
    /// Oldest first.
    pub entries: Vec<Entry>,
}

impl Wallet {
    pub fn open(savings: i64, today: Date, paid_to: Date) -> Self {
        Wallet { savings, paid_to, entries: vec![Entry { date: today, kind: Kind::Opening, amount: savings, club: None, text: String::new() }] }
    }

    fn record(&mut self, e: Entry) {
        self.entries.push(e);
        let extra = self.entries.len().saturating_sub(KEEP_ENTRIES);
        self.entries.drain(..extra);
    }
}

/// The wallet as it stands. Saves from before the wallet open it with the
/// savings My Profile used to show: every week in the job at today's wage.
pub fn current(career: &Career) -> Cow<'_, Wallet> {
    if let Some(w) = &career.wallet {
        return Cow::Borrowed(w);
    }
    let (p, today) = (&career.profile, career.date);
    let started = p.started.or(career.board.appointed).unwrap_or(today);
    let weeks = started.days_until(today).max(0) / 7;
    let paid_to = if super::extra::jobs::out_of_work(career) { today } else { started.add_days(weeks * 7).min(today) };
    Cow::Owned(Wallet::open(p.background.savings() + weeks * p.wage_weekly, today, paid_to))
}

fn opened(career: &mut Career) -> &mut Wallet {
    let w = current(career).into_owned();
    career.wallet.insert(w)
}

/// Pays the wages earned since the last pay day. Call it before the wage,
/// the club or the job changes.
pub fn settle_pay(career: &mut Career) {
    let (today, wage, club) = (career.date, career.profile.wage_weekly, career.club_id);
    let working = !super::extra::jobs::out_of_work(career);
    let w = opened(career);
    let days = w.paid_to.days_until(today).max(0);
    w.paid_to = today;
    let pay = wage * days / 7;
    if !working || pay <= 0 {
        return;
    }
    w.savings += pay;
    let month = |d: Date| (d.year, d.month);
    match w.entries.iter_mut().rev().find(|e| e.kind == Kind::Wages && e.club == Some(club) && month(e.date) == month(today)) {
        Some(e) => {
            e.amount += pay;
            e.date = today;
        }
        None => w.record(Entry { date: today, kind: Kind::Wages, amount: pay, club: Some(club), text: String::new() }),
    }
}

/// What the player can spend: savings, or an owner's private wealth.
pub fn purse(world: &World, career: &Career) -> i64 {
    match owner_id(world, career) {
        Some(id) => world.owner(id).map_or(0, |o| o.wealth),
        None => current(career).savings,
    }
}

/// Buys something with the player's own money. Refuses what the player
/// cannot afford: there is no personal debt.
pub fn spend(world: &mut World, career: &mut Career, amount: i64, on: &str) -> Result<(), String> {
    if amount <= 0 {
        return Err("The price must be above zero.".into());
    }
    let have = purse(world, career);
    if have < amount {
        return Err(format!("You cannot afford that. It costs {} and you have {}.", market::money(amount), market::money(have)));
    }
    change(world, career, Kind::Spent, -amount, on);
    Ok(())
}

/// Money for something the player sold.
pub fn receive(world: &mut World, career: &mut Career, amount: i64, from: &str) {
    if amount > 0 {
        change(world, career, Kind::Received, amount, from);
    }
}

fn change(world: &mut World, career: &mut Career, kind: Kind, amount: i64, text: &str) {
    let owner = owner_id(world, career);
    if let Some(o) = owner.and_then(|id| world.owners.iter_mut().find(|o| o.id == id)) {
        o.wealth += amount;
    }
    let today = career.date;
    let w = opened(career);
    if owner.is_none() {
        w.savings += amount;
    }
    w.record(Entry { date: today, kind, amount, club: None, text: text.to_string() });
}

fn owner_id(world: &World, career: &Career) -> Option<Id> {
    career.seat.owner.then(|| world.club(career.club_id).map(|c| c.owner_id)).flatten()
}

/// One line on My Profile.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Line {
    pub date: Date,
    pub text: String,
    pub amount: i64,
}

/// The latest lines, newest first. An owner lives off private wealth, so
/// opening savings are left out there.
pub fn lines(world: &World, career: &Career, count: usize) -> Vec<Line> {
    let w = current(career);
    w.entries
        .iter()
        .rev()
        .filter(|e| !(career.seat.owner && e.kind == Kind::Opening))
        .take(count)
        .map(|e| Line {
            date: e.date,
            text: match e.kind {
                Kind::Opening => "Savings brought forward".into(),
                Kind::Wages => format!("Wages from {}", e.club.and_then(|c| world.club(c)).map_or("your club", |c| c.name.as_str())),
                Kind::Spent | Kind::Received => e.text.clone(),
            },
            amount: e.amount,
        })
        .collect()
}
