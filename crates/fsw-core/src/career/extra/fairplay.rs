//! Financial rules: a limit on wages against revenue and on the season's
//! loss, checked for the career's club. The first breach brings a fine, the
//! second a transfer embargo, a third a points deduction. Other clubs are
//! shown on the monitor but are not punished: their spending is the game's.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::career::pages::{ccell, cell, fact, facts, meter, note, row, tab, table, toned, Page};
use crate::career::{market, Career, Ledger};
use crate::date::Date;
use crate::model::{Id, World};

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Verdict {
    pub year: i32,
    pub club: Id,
    pub wage_pct: u32,
    pub loss: i64,
    pub allowed_loss: i64,
    pub breach: bool,
    pub sanction: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct FairPlay {
    #[serde(default)]
    pub history: Vec<Verdict>,
    /// Breaches in a row at the current club.
    #[serde(default)]
    pub strikes: u8,
    /// No signings for a fee until this date.
    #[serde(default)]
    pub embargo_until: Option<Date>,
    /// Other clubs' embargoes (from a pack's starting sanctions): club to
    /// the last day.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub embargoes: BTreeMap<Id, Date>,
    /// Points taken off this season: club to points.
    #[serde(default)]
    pub deductions: BTreeMap<Id, u16>,
    /// The month of the last in-season warning.
    #[serde(default)]
    pub warned: i32,
}

/// Wages may be this share of revenue: the league's own figure where its
/// rules set one, else 70% in the top two divisions and 85% below.
pub fn wage_limit(world: &World, club: Id) -> u32 {
    let c = world.club(club);
    let set = c.and_then(|c| world.competition(c.competition_id)).and_then(|k| k.record.rules.registration.wage_ratio_pct);
    match set {
        Some(pct) => u32::from(pct),
        None if c.map(|c| c.tier).unwrap_or(3) <= 2 => 70,
        None => 85,
    }
}

/// Revenue the rules count: no owner money and no transfer fees.
pub fn revenue(l: &Ledger) -> i64 {
    l.gate + l.tv + l.commercial + l.sponsorship + l.prize
}

pub fn wages(l: &Ledger) -> i64 {
    l.player_wages + l.staff_wages
}

/// The loss the rules count: youth and facilities spending is exempt, and
/// transfer fees count at a third (spread over the contract).
pub fn loss(l: &Ledger) -> i64 {
    let spend = wages(l) + l.fees_and_bonuses + l.loans + (l.transfers_out - l.transfers_in) / 3;
    (spend - revenue(l)).max(0)
}

/// A loss up to 15% of revenue is allowed, and the owner may cover as much again.
pub fn allowed_loss(l: &Ledger) -> i64 {
    let base = revenue(l) * 15 / 100;
    base + l.owner_funding.min(base)
}

pub fn wage_pct(l: &Ledger) -> u32 {
    let r = revenue(l).max(1);
    (wages(l) * 100 / r).clamp(0, 999) as u32
}

pub struct Status {
    pub wage_pct: u32,
    pub limit: u32,
    pub loss: i64,
    pub allowed: i64,
    pub breach: bool,
    /// Too early in the season to judge.
    pub early: bool,
}

pub fn status(world: &World, career: &Career, club: Id) -> Status {
    let l = career.clubs.get(&club).map(|c| c.ledger.clone()).unwrap_or_default();
    let limit = wage_limit(world, club);
    let early = wages(&l) == 0
        || revenue(&l) == 0
        || career.season.fixtures.iter().filter(|f| f.result.is_some() && f.home == club && f.competition_id != 0).count() < 4;
    let (w, ls, al) = (wage_pct(&l), loss(&l), allowed_loss(&l));
    Status { wage_pct: w, limit, loss: ls, allowed: al, breach: !early && (w > limit || ls > al), early }
}

pub fn embargo(career: &Career) -> Option<Date> {
    career.extra.fairplay.embargo_until.filter(|d| *d >= career.date)
}

/// Any club's embargo: the career club's, or one a club started under.
pub fn club_embargo(career: &Career, club: Id) -> Option<Date> {
    let own = if club == career.club_id { embargo(career) } else { None };
    own.or_else(|| career.extra.fairplay.embargoes.get(&club).copied().filter(|d| *d >= career.date))
}

/// Stops a paid signing while the club is under an embargo.
pub fn signing_check(career: &Career, fee: i64) -> Result<(), String> {
    match embargo(career) {
        Some(d) if fee > 0 => Err(format!(
            "The club is under a transfer embargo for breaking the financial rules until {d}. Free agents and loans without a fee are still allowed."
        )),
        _ => Ok(()),
    }
}

pub fn deduction(career: &Career, club: Id) -> u16 {
    career.extra.fairplay.deductions.get(&club).copied().unwrap_or(0)
}

/// A warning once a month while the club is on course to break the rules.
pub fn monthly(world: &World, career: &mut Career) {
    if !career.seat.at_club() || career.sacked {
        return;
    }
    let s = status(world, career, career.club_id);
    let stamp = career.date.year * 12 + i32::from(career.date.month);
    if s.breach && career.extra.fairplay.warned != stamp {
        career.extra.fairplay.warned = stamp;
        let why = if s.wage_pct > s.limit {
            format!("wages are {}% of revenue against a limit of {}%", s.wage_pct, s.limit)
        } else {
            format!("the loss so far is {} against an allowance of {}", market::money(s.loss), market::money(s.allowed))
        };
        career.message("Finance director", "Financial rules warning", format!("We are on course to break the league's financial rules: {why}. The club is judged at the end of the season. See Financial rules in the Club menu."));
    }
}

/// The end-of-season judgement, made before the ledgers are cleared.
pub fn season_end(world: &mut World, career: &mut Career) {
    career.extra.fairplay.deductions.clear();
    if !career.seat.at_club() {
        return;
    }
    let club = career.club_id;
    let l = career.clubs.get(&club).map(|c| c.ledger.clone()).unwrap_or_default();
    let limit = wage_limit(world, club);
    let (w, ls, al) = (wage_pct(&l), loss(&l), allowed_loss(&l));
    let breach = revenue(&l) > 0 && (w > limit || ls > al);
    let year = career.season.year;
    let mut sanction = String::new();
    if breach {
        career.extra.fairplay.strikes = career.extra.fairplay.strikes.saturating_add(1);
        let fine = (revenue(&l) * 2 / 100 / 1000 * 1000).max(1_000);
        match career.extra.fairplay.strikes {
            1 => {
                sanction = format!("Fined {}", market::money(fine));
            }
            2 => {
                career.extra.fairplay.embargo_until = Some(Date::new(year + 1, 12, 31));
                sanction = format!("Fined {} and banned from paying transfer fees until the end of the year", market::money(fine));
            }
            _ => {
                career.extra.fairplay.embargo_until = Some(Date::new(year + 2, 6, 30));
                career.extra.fairplay.deductions.insert(club, 3);
                sanction = format!("Fined {}, a season-long ban on paying transfer fees and 3 points deducted next season", market::money(fine));
            }
        }
        if let Some(c) = world.clubs.iter_mut().find(|c| c.id == club) {
            c.finances.balance -= fine;
        }
        let why = if w > limit {
            format!("Wages were {w}% of revenue (limit {limit}%).")
        } else {
            format!("The loss of {} was over the allowance of {}.", market::money(ls), market::money(al))
        };
        career.message(
            "League office",
            "Financial rules: sanction",
            format!("The club broke the financial rules last season. {why} Sanction: {sanction}. A further breach brings a heavier penalty."),
        );
        let name = world.club(club).map(|c| c.name.clone()).unwrap_or_default();
        crate::career::news::club_story(
            world,
            career,
            crate::career::news::Category::Club,
            &format!("{name} punished under financial rules"),
            &format!("The league has sanctioned {name}: {}.", sanction.to_lowercase()),
            70,
        );
    } else if career.extra.fairplay.strikes > 0 {
        career.extra.fairplay.strikes -= 1;
        career.message(
            "League office",
            "Financial rules: in order",
            "The club's accounts met the financial rules last season. One earlier breach has been cleared from the record.".into(),
        );
    }
    career.extra.fairplay.history.push(Verdict { year, club, wage_pct: w, loss: ls, allowed_loss: al, breach, sanction });
    if career.extra.fairplay.history.len() > 30 {
        career.extra.fairplay.history.remove(0);
    }
}

pub fn badge(world: &World, career: &Career) -> usize {
    usize::from(career.seat.at_club() && (status(world, career, career.club_id).breach || embargo(career).is_some()))
}

pub fn page(world: &World, career: &Career) -> Page {
    let club = career.club_id;
    let s = status(world, career, club);
    let l = career.clubs.get(&club).map(|c| c.ledger.clone()).unwrap_or_default();
    let mut first = vec![
        note("Two tests are applied to the season's accounts when the season ends. Youth and facilities spending does not count, transfer fees count at a third, and the owner may cover part of a loss."),
        meter("Wages against revenue", (100.0 - s.wage_pct as f32 * 100.0 / (s.limit as f32 * 1.5)).clamp(0.0, 100.0), format!("{}% (limit {}%)", s.wage_pct, s.limit)),
        facts(
            "This season so far",
            vec![
                fact("Revenue counted", market::money(revenue(&l))).tip("Gate, television, commercial, sponsorship and prize money."),
                fact("Wages", market::money(wages(&l))),
                fact("Loss counted", market::money(s.loss)).tone(if s.loss > s.allowed { "bad" } else { "" }),
                fact("Loss allowed", market::money(s.allowed)).tip("15% of revenue, and the owner's funding can cover as much again."),
                fact("Standing", if s.early { "Too early in the season to judge" } else if s.breach { "On course to break the rules" } else { "Within the rules" }).tone(if s.breach { "bad" } else if s.early { "" } else { "good" }),
                fact("Earlier breaches on record", career.extra.fairplay.strikes.to_string()),
            ],
        ),
    ];
    if let Some(d) = embargo(career) {
        first.push(toned(format!("Transfer embargo: the club cannot pay a transfer fee until {d}."), "bad"));
    }
    let ded = deduction(career, club);
    if ded > 0 {
        first.push(toned(format!("{ded} points have been deducted this season."), "bad"));
    }
    first.push(facts(
        "Sanctions",
        vec![
            fact("First breach", "A fine of 2% of revenue"),
            fact("Second in a row", "The fine, and no transfer fees for half a season"),
            fact("Third in a row", "The fine, no transfer fees for a season and 3 points deducted"),
            fact("A clean season", "Clears one breach from the record"),
        ],
    ));
    let hist: Vec<_> = career
        .extra
        .fairplay
        .history
        .iter()
        .rev()
        .map(|v| {
            row(vec![
                cell(format!("{}/{}", v.year, (v.year + 1) % 100)),
                ccell(world, v.club),
                cell(format!("{}%", v.wage_pct)),
                cell(market::money(v.loss)),
                cell(market::money(v.allowed_loss)),
                cell(if v.breach { v.sanction.clone() } else { "Passed".into() }).tone(if v.breach { "bad" } else { "good" }),
            ])
        })
        .collect();
    // The division, for comparison.
    let comp = world.club(club).map(|c| c.competition_id).unwrap_or(0);
    let mut league: Vec<(u32, Id, i64)> = career
        .season
        .leagues
        .get(&comp)
        .cloned()
        .unwrap_or_default()
        .into_iter()
        .map(|id| {
            let l = career.clubs.get(&id).map(|c| c.ledger.clone()).unwrap_or_default();
            (wage_pct(&l), id, revenue(&l))
        })
        .collect();
    league.sort();
    let lrows = league
        .into_iter()
        .map(|(pct, id, rev)| {
            let st = status(world, career, id);
            row(vec![
                ccell(world, id),
                cell(market::money(rev)),
                cell(format!("{pct}%")).tone(if pct > st.limit { "bad" } else { "" }),
                cell(if st.early {
                    "Too early"
                } else if st.breach {
                    "Over the limit"
                } else {
                    "Within the rules"
                })
                .tone(if st.breach { "bad" } else { "" }),
            ])
            .tone(if id == club { "good" } else { "" })
        })
        .collect();
    Page {
        title: "Financial rules".into(),
        intro: "The league's spending rules, where the club stands and what a breach costs.".into(),
        tabs: vec![
            tab("now", "This season", first).badge(badge(world, career)),
            tab(
                "league",
                "The division",
                vec![
                    note("Every club's wages against revenue this season. Only your club is sanctioned in this version."),
                    table("Wages against revenue", &["Club", "Revenue", "Wages", "Standing"], lrows, "No clubs."),
                ],
            ),
            tab(
                "history",
                "Past seasons",
                vec![table("Judgements", &["Season", "Club", "Wages", "Loss", "Allowed", "Result"], hist, "No season has been judged yet.")],
            ),
        ],
        ..Default::default()
    }
}

pub fn run(_world: &mut World, _career: &mut Career, _command: &str, _args: &Value) -> Result<String, String> {
    Err("Nothing to do here.".into())
}
