//! Financial rules: a limit on wages against revenue and on the season's
//! loss, checked for every club at season end. Sanctions scale with both the
//! severity of the breach (minor, serious, extreme) and repeat offences:
//! fines, transfer embargoes and points deductions.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::career::pages::{ccell, cell, fact, facts, meter, note, row, tab, table, toned, Page};
use crate::career::{market, Career, Ledger};
use crate::date::Date;
use crate::model::{Id, World};

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "snake_case")]
pub enum Severity {
    #[default]
    None,
    Minor,
    Serious,
    Extreme,
}

impl Severity {
    pub fn label(self) -> &'static str {
        match self {
            Severity::None => "Within the rules",
            Severity::Minor => "Minor breach",
            Severity::Serious => "Serious breach",
            Severity::Extreme => "Extreme breach",
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Verdict {
    pub year: i32,
    pub club: Id,
    pub wage_pct: u32,
    pub loss: i64,
    pub allowed_loss: i64,
    pub breach: bool,
    #[serde(default)]
    pub severity: Severity,
    pub sanction: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct SeasonFinance {
    pub year: i32,
    pub revenue: i64,
    /// Signed operating result counted by financial rules (`spend - revenue`;
    /// negative means a profit that can offset losses in the rolling 3-year
    /// PSR window).
    pub net_loss: i64,
    pub allowed: i64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct FairPlay {
    #[serde(default)]
    pub history: Vec<Verdict>,
    /// Notable AI club sanctions (embargoes and points deductions).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ai_history: Vec<Verdict>,
    /// Breaches in a row at the current club.
    #[serde(default)]
    pub strikes: u8,
    /// Consecutive breaches at AI clubs (club id to strike count).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub ai_strikes: BTreeMap<Id, u8>,
    /// No signings for a fee until this date.
    #[serde(default)]
    pub embargo_until: Option<Date>,
    /// Other clubs' embargoes (from a pack's starting sanctions or FFP): club to
    /// the last day.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub embargoes: BTreeMap<Id, Date>,
    /// Points taken off this season: club to points.
    #[serde(default)]
    pub deductions: BTreeMap<Id, u16>,
    /// Points to be taken off next season, decided at this season's end.
    /// They move into `deductions` once the final tables are settled, so a
    /// sanction for next season never changes this season's table.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub next_deductions: BTreeMap<Id, u16>,
    /// The month of the last in-season warning.
    #[serde(default)]
    pub warned: i32,
    /// Rolling 3-season financial ledger per club for multi-year PSR evaluation.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub rolling: BTreeMap<Id, Vec<SeasonFinance>>,
}

/// Wages may be this share of revenue: the league's own figure (or pack
/// financial rules' `squad_cost_ratio_pct`) where set, else 70% in the top
/// two divisions and 85% below.
pub fn wage_limit(world: &World, club: Id) -> u32 {
    let c = world.club(club);
    let set = c.and_then(|c| world.competition(c.competition_id)).and_then(|k| {
        k.record
            .rules
            .registration
            .wage_ratio_pct
            .or_else(|| k.record.financial_rules.as_ref().and_then(|f| f.squad_cost_ratio_pct))
    });
    match set {
        Some(pct) => u32::from(pct),
        None if c.map(|c| c.tier).unwrap_or(3) <= 2 => 70,
        None => 85,
    }
}

/// Optional explicit 3-year PSR loss limit from the league's `PackFinancialRules`.
pub fn three_year_loss_limit(world: &World, club: Id) -> Option<i64> {
    world
        .club(club)
        .and_then(|c| world.competition(c.competition_id))
        .and_then(|k| k.record.financial_rules.as_ref())
        .and_then(|f| f.three_year_loss_limit_gbp)
        .filter(|&v| v > 0)
}

/// Optional maximum points deduction cap from the league's `PackFinancialRules`.
pub fn max_points_deduction(world: &World, club: Id) -> Option<u16> {
    world
        .club(club)
        .and_then(|c| world.competition(c.competition_id))
        .and_then(|k| k.record.financial_rules.as_ref())
        .and_then(|f| f.max_points_deduction)
        .filter(|&v| v > 0)
        .map(u16::from)
}

/// Revenue the rules count: no owner money and no transfer fees.
pub fn revenue(l: &Ledger) -> i64 {
    l.gate + l.tv + l.commercial + l.sponsorship + l.prize
}

pub fn wages(l: &Ledger) -> i64 {
    l.player_wages + l.staff_wages
}

/// Signed operating loss counted by the rules (`spend - revenue`; negative =
/// operating profit). Youth and facilities spending is exempt, and transfer
/// fees count at a third (spread over the contract).
pub fn net_loss(l: &Ledger) -> i64 {
    let spend = wages(l) + l.fees_and_bonuses + l.loans + (l.transfers_out - l.transfers_in) / 3;
    spend - revenue(l)
}

/// The loss the rules count: youth and facilities spending is exempt, and
/// transfer fees count at a third (spread over the contract).
pub fn loss(l: &Ledger) -> i64 {
    net_loss(l).max(0)
}

/// A loss up to 15% of revenue is allowed, and the owner may cover as much again.
pub fn allowed_loss(l: &Ledger) -> i64 {
    let base = revenue(l) * 15 / 100;
    base + l.owner_funding.min(base)
}

/// Computes the club's rolling 3-season PSR position: `(cumulative_loss,
/// cumulative_allowance, seasons_counted)`. Profits in earlier seasons within
/// the 3-year window offset later losses. If `current` is provided, it is
/// combined with up to the 2 most recent completed seasons.
pub fn rolling_psr(world: &World, career: &Career, club: Id, current: Option<&Ledger>) -> (i64, i64, usize) {
    let hist = career.extra.fairplay.rolling.get(&club).map(Vec::as_slice).unwrap_or(&[]);
    let take_prev = if current.is_some() { 2 } else { 3 };
    let prev = &hist[hist.len().saturating_sub(take_prev)..];
    let mut sum_net: i64 = prev.iter().map(|s| s.net_loss).sum();
    let mut sum_allowed: i64 = prev.iter().map(|s| s.allowed).sum();
    let mut seasons = prev.len();
    if let Some(l) = current {
        sum_net = sum_net.saturating_add(net_loss(l));
        sum_allowed = sum_allowed.saturating_add(allowed_loss(l));
        seasons += 1;
    }
    let eff_allowed = match three_year_loss_limit(world, club) {
        Some(cap) => cap,
        None => sum_allowed,
    };
    (sum_net.max(0), eff_allowed, seasons)
}

pub fn wage_pct(l: &Ledger) -> u32 {
    let r = revenue(l).max(1);
    (wages(l) * 100 / r).clamp(0, 999) as u32
}

/// Classifies a breach by how far the club exceeded the loss allowance (as a
/// share of revenue) and the wage-to-revenue limit.
pub fn classify_breach(rev: i64, w: u32, limit: u32, ls: i64, al: i64) -> Severity {
    if rev <= 0 || (w <= limit && ls <= al) {
        return Severity::None;
    }
    let excess_loss = (ls - al).max(0);
    let loss_excess_pct = ((excess_loss * 100) / rev.max(1)) as u32;
    let wage_excess = w.saturating_sub(limit);
    if loss_excess_pct >= 50 || wage_excess >= 60 {
        Severity::Extreme
    } else if loss_excess_pct >= 25 || wage_excess >= 30 {
        Severity::Serious
    } else {
        Severity::Minor
    }
}

/// Computes the financial fine, optional transfer embargo end date, and points
/// deduction for a breach given its severity, metrics and consecutive strikes.
fn penalty_for(year: i32, rev: i64, w: u32, limit: u32, ls: i64, al: i64, sev: Severity, strikes: u8, max_pts: Option<u16>) -> (i64, Option<Date>, u16) {
    let excess_loss = (ls - al).max(0);
    let loss_excess_pct = ((excess_loss * 100) / rev.max(1)) as u32;
    let wage_excess = w.saturating_sub(limit);
    let raw_fine = match sev {
        Severity::None => 0,
        Severity::Minor => (rev * 2 / 100).max(excess_loss * 10 / 100).min(rev * 6 / 100),
        Severity::Serious => (rev * 5 / 100 + excess_loss * 10 / 100).min(rev * 12 / 100),
        Severity::Extreme => (rev * 8 / 100 + excess_loss * 15 / 100).min(rev * 20 / 100),
    };
    let fine = (raw_fine / 1000 * 1000).max(1_000);
    let sev_level = match sev {
        Severity::None => 0,
        Severity::Minor => 1,
        Severity::Serious => 2,
        Severity::Extreme => 3,
    };
    let level = strikes.max(sev_level);
    match level {
        0 => (0, None, 0),
        1 => (fine, None, 0),
        2 => (fine, Some(Date::new(year + 1, 12, 31)), 0),
        _ => {
            let extra_pts = if sev == Severity::Extreme {
                (loss_excess_pct.saturating_sub(50) / 25).min(6) + (wage_excess.saturating_sub(60) / 30).min(3)
            } else {
                0
            };
            let mut pts = (3 + extra_pts).clamp(3, 12) as u16;
            if let Some(cap) = max_pts {
                pts = pts.min(cap).max(1);
            }
            (fine, Some(Date::new(year + 2, 6, 30)), pts)
        }
    }
}

fn sanction_text(fine: i64, embargo: Option<Date>, pts: u16) -> String {
    match (embargo, pts) {
        (None, 0) => format!("Fined {}", market::money(fine)),
        (Some(_), 0) => format!("Fined {} and banned from paying transfer fees until the end of the year", market::money(fine)),
        (Some(_), p) => format!("Fined {}, a season-long ban on paying transfer fees and {p} points deducted next season", market::money(fine)),
        (None, p) => format!("Fined {} and {p} points deducted next season", market::money(fine)),
    }
}

pub struct Status {
    pub wage_pct: u32,
    pub limit: u32,
    pub loss: i64,
    pub allowed: i64,
    pub breach: bool,
    pub severity: Severity,
    /// Strong liquid reserves shield the club from escalation beyond a minor fine.
    pub cash_safe: bool,
    /// Too early in the season to judge.
    pub early: bool,
}

pub fn status(world: &World, career: &Career, club: Id) -> Status {
    let l = career.clubs.get(&club).map(|c| c.ledger.clone()).unwrap_or_default();
    let limit = wage_limit(world, club);
    let rev = revenue(&l);
    let early = wages(&l) == 0
        || rev == 0
        || career.season.fixtures.iter().filter(|f| f.result.is_some() && f.home == club && f.competition_id != 0).count() < 4;
    let w = wage_pct(&l);
    let (ls, al, _) = rolling_psr(world, career, club, Some(&l));
    let balance = world.club(club).map(|c| c.finances.balance).unwrap_or(0);
    let cash_safe = is_cash_safe(balance, rev, ls, al);
    let severity = if early {
        Severity::None
    } else {
        match classify_breach(rev, w, limit, ls, al) {
            Severity::None => Severity::None,
            _ if cash_safe => Severity::Minor,
            s => s,
        }
    };
    Status { wage_pct: w, limit, loss: ls, allowed: al, breach: severity != Severity::None, severity, cash_safe, early }
}

pub fn embargo(career: &Career) -> Option<Date> {
    let own = career.extra.fairplay.embargo_until.filter(|d| *d >= career.date);
    let club = career.extra.fairplay.embargoes.get(&career.club_id).copied().filter(|d| *d >= career.date);
    match (own, club) {
        (Some(a), Some(b)) => Some(a.max(b)),
        (a, b) => a.or(b),
    }
}

/// Any club's embargo: the career club's, or one a club started under / earned via FFP.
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

/// Points to come off next season (decided at this season's end).
pub fn next_deduction(career: &Career, club: Id) -> u16 {
    career.extra.fairplay.next_deductions.get(&club).copied().unwrap_or(0)
}

/// The new season starts: last season's deductions are done with, and the
/// ones decided at its end now count.
pub fn start_new_season(career: &mut Career) {
    let fp = &mut career.extra.fairplay;
    fp.deductions = std::mem::take(&mut fp.next_deductions);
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
        let why = if s.loss > s.allowed && s.wage_pct > s.limit {
            format!(
                "wages are {}% of revenue (limit {}%) and the loss so far is {} against an allowance of {}",
                s.wage_pct,
                s.limit,
                market::money(s.loss),
                market::money(s.allowed)
            )
        } else if s.wage_pct > s.limit {
            format!("wages are {}% of revenue against a limit of {}%", s.wage_pct, s.limit)
        } else {
            format!("the loss so far is {} against an allowance of {}", market::money(s.loss), market::money(s.allowed))
        };
        let risk = if s.cash_safe {
            "Strong cash reserves shield the club from a transfer embargo or points deduction, limiting any sanction to a minor fine."
        } else {
            match s.severity {
                Severity::Extreme => "At this scale it would be an extreme breach — risking a heavy fine, a season-long transfer embargo and a points deduction even on a first offence.",
                Severity::Serious => "At this scale it would be a serious breach — risking a larger fine and a transfer embargo even on a first offence.",
                Severity::Minor | Severity::None => "At this scale it would be a minor breach (a fine on a first offence, escalating on repeat breaches).",
            }
        };
        career.message(
            "Finance director",
            "Financial rules warning",
            format!("We are on course to break the league's financial rules: {why}. {risk} The club is judged at the end of the season. See Financial rules in the Club menu."),
        );
    }
}

/// A club is shielded from escalating into a transfer embargo or points
/// deduction when either (a) it kept its loss within the allowance while
/// holding strong reserves relative to its annual revenue, or (b) its liquid
/// bank balance comfortably dwarfs both its annual revenue and operating loss
/// so it is nowhere near financial distress. Scales cleanly across every tier
/// and currency without hardcoded pound floors.
pub fn is_cash_safe(balance: i64, rev: i64, ls: i64, al: i64) -> bool {
    if rev <= 0 || balance <= 0 {
        return false;
    }
    let within_loss = ls <= al && balance >= rev.saturating_mul(2);
    let deep_reserves = balance >= rev.saturating_mul(3) && balance >= ls.max(0).saturating_mul(5);
    within_loss || deep_reserves
}

fn push_rolling(career: &mut Career, club: Id, year: i32, l: &Ledger) {
    let rev = revenue(l);
    if rev <= 0 {
        return;
    }
    let entry = career.extra.fairplay.rolling.entry(club).or_default();
    let rec = SeasonFinance { year, revenue: rev, net_loss: net_loss(l), allowed: allowed_loss(l) };
    if let Some(last) = entry.last_mut().filter(|e| e.year == year) {
        *last = rec;
    } else {
        entry.push(rec);
    }
    if entry.len() > 3 {
        let extra = entry.len() - 3;
        entry.drain(..extra);
    }
}

/// The end-of-season judgement, made before the ledgers are cleared.
pub fn season_end(world: &mut World, career: &mut Career) {
    career.extra.fairplay.next_deductions.clear();
    let year = career.season.year;
    let user_club = if career.seat.at_club() && !career.sacked { Some(career.club_id) } else { None };
    let user_comp = user_club.and_then(|id| world.club(id)).map(|c| c.competition_id);

    // 1. Judge the career's club.
    if let Some(club) = user_club {
        let l = career.clubs.get(&club).map(|c| c.ledger.clone()).unwrap_or_default();
        let limit = wage_limit(world, club);
        let max_pts = max_points_deduction(world, club);
        let rev = revenue(&l);
        let w = wage_pct(&l);
        let (ls, al, _) = rolling_psr(world, career, club, Some(&l));
        let balance = world.club(club).map(|c| c.finances.balance).unwrap_or(0);
        let cash_safe = is_cash_safe(balance, rev, ls, al);
        let sev = match classify_breach(rev, w, limit, ls, al) {
            Severity::None => Severity::None,
            _ if cash_safe => Severity::Minor,
            s => s,
        };
        let breach = sev != Severity::None;
        let mut sanction = String::new();
        if breach {
            let strikes = if cash_safe {
                1
            } else {
                career.extra.fairplay.strikes = career.extra.fairplay.strikes.saturating_add(1);
                career.extra.fairplay.strikes
            };
            let (fine, emb, pts) = penalty_for(year, rev, w, limit, ls, al, sev, strikes, max_pts);
            if let Some(until) = emb {
                career.extra.fairplay.embargo_until = Some(career.extra.fairplay.embargo_until.map(|d| d.max(until)).unwrap_or(until));
            }
            if pts > 0 {
                career.extra.fairplay.next_deductions.insert(club, pts);
            }
            sanction = sanction_text(fine, emb, pts);
            if let Some(c) = world.clubs.iter_mut().find(|c| c.id == club) {
                c.finances.balance -= fine;
            }
            if let Some(cs) = career.clubs.get_mut(&club) {
                cs.ledger.ffp_fines += fine;
            }
            let why = if ls > al && w > limit {
                format!(
                    "Wages were {w}% of revenue (limit {limit}%) and the loss of {} exceeded the allowance of {}.",
                    market::money(ls),
                    market::money(al)
                )
            } else if w > limit {
                format!("Wages were {w}% of revenue (limit {limit}%).")
            } else {
                format!("The loss of {} was over the allowance of {}.", market::money(ls), market::money(al))
            };
            career.message(
                "League office",
                "Financial rules: sanction",
                format!("The club committed a {} last season. {why} Sanction: {sanction}.", sev.label().to_lowercase()),
            );
            let name = world.club(club).map(|c| c.name.clone()).unwrap_or_default();
            crate::career::news::club_story(
                world,
                career,
                crate::career::news::Category::Club,
                &format!("{name} punished under financial rules"),
                &format!("The league has sanctioned {name} for a {}: {}.", sev.label().to_lowercase(), sanction.to_lowercase()),
                if pts > 0 { 85 } else { 70 },
            );
        } else if career.extra.fairplay.strikes > 0 {
            career.extra.fairplay.strikes -= 1;
            career.message(
                "League office",
                "Financial rules: in order",
                "The club's accounts met the financial rules last season. One earlier breach has been cleared from the record.".into(),
            );
        }
        career.extra.fairplay.history.push(Verdict { year, club, wage_pct: w, loss: ls, allowed_loss: al, breach, severity: sev, sanction });
        push_rolling(career, club, year, &l);
    }

    // 2. Judge AI clubs so extreme or repeated overspending brings real sanctions and stories.
    let ai_ids: Vec<(Id, String, Id, u8, i64)> = world
        .clubs
        .iter()
        .filter(|c| Some(c.id) != user_club)
        .map(|c| (c.id, c.name.clone(), c.competition_id, c.tier, c.finances.balance))
        .collect();
    for (club, name, comp_id, tier, balance) in ai_ids {
        let Some(cs) = career.clubs.get(&club) else { continue };
        let l = cs.ledger.clone();
        let rev = revenue(&l);
        if rev <= 0 {
            continue;
        }
        let limit = wage_limit(world, club);
        let max_pts = max_points_deduction(world, club);
        let w = wage_pct(&l);
        let (ls, al, _) = rolling_psr(world, career, club, Some(&l));
        let cash_safe = is_cash_safe(balance, rev, ls, al);
        let sev = match classify_breach(rev, w, limit, ls, al) {
            Severity::None => Severity::None,
            _ if cash_safe => Severity::Minor,
            s => s,
        };
        if sev == Severity::None {
            if let Some(st) = career.extra.fairplay.ai_strikes.get_mut(&club) {
                if *st <= 1 {
                    career.extra.fairplay.ai_strikes.remove(&club);
                } else {
                    *st -= 1;
                }
            }
            push_rolling(career, club, year, &l);
            continue;
        }
        let strikes = if cash_safe {
            1
        } else {
            let e = career.extra.fairplay.ai_strikes.entry(club).or_insert(0);
            *e = e.saturating_add(1);
            *e
        };
        // Only escalate AI clubs into embargoes/deductions on serious/extreme breaches
        // or repeat strikes, keeping minor accounting blips to fines.
        let (fine, emb, pts) = penalty_for(year, rev, w, limit, ls, al, sev, strikes, max_pts);
        if let Some(c) = world.clubs.iter_mut().find(|c| c.id == club) {
            c.finances.balance -= fine;
        }
        if let Some(cs) = career.clubs.get_mut(&club) {
            cs.ledger.ffp_fines += fine;
        }
        if let Some(until) = emb {
            let prev = career.extra.fairplay.embargoes.get(&club).copied();
            career.extra.fairplay.embargoes.insert(club, prev.map(|d| d.max(until)).unwrap_or(until));
        }
        if pts > 0 {
            career.extra.fairplay.next_deductions.insert(club, pts);
        }
        if emb.is_some() || pts > 0 {
            let sanction = sanction_text(fine, emb, pts);
            if Some(comp_id) == user_comp || tier == 1 {
                career.extra.fairplay.ai_history.push(Verdict {
                    year,
                    club,
                    wage_pct: w,
                    loss: ls,
                    allowed_loss: al,
                    breach: true,
                    severity: sev,
                    sanction: sanction.clone(),
                });
                crate::career::news::club_story(
                    world,
                    career,
                    crate::career::news::Category::Club,
                    &format!("{name} hit with financial rules sanction"),
                    &format!("The league has punished {name} for a {}: {}.", sev.label().to_lowercase(), sanction.to_lowercase()),
                    if pts > 0 { 80 } else { 65 },
                );
            }
        }
        push_rolling(career, club, year, &l);
    }

    if career.extra.fairplay.history.len() > 30 {
        let extra = career.extra.fairplay.history.len() - 30;
        career.extra.fairplay.history.drain(..extra);
    }
    if career.extra.fairplay.ai_history.len() > 40 {
        let extra = career.extra.fairplay.ai_history.len() - 40;
        career.extra.fairplay.ai_history.drain(..extra);
    }
}

pub fn badge(world: &World, career: &Career) -> usize {
    usize::from(career.seat.at_club() && (status(world, career, career.club_id).breach || embargo(career).is_some()))
}

pub fn page(world: &World, career: &Career) -> Page {
    let club = career.club_id;
    let s = status(world, career, club);
    let l = career.clubs.get(&club).map(|c| c.ledger.clone()).unwrap_or_default();
    let (_, _, psr_seasons) = rolling_psr(world, career, club, Some(&l));
    let standing = if s.early {
        "Too early in the season to judge"
    } else {
        s.severity.label()
    };
    let loss_label = if psr_seasons > 1 {
        format!("Rolling {psr_seasons}-season loss")
    } else {
        "Loss counted".into()
    };
    let mut first = vec![
        note("Two tests are applied to every club's accounts when the season ends: wages against revenue and rolling three-season profit & sustainability (PSR). Youth and facilities spending does not count, transfer fees count at a third, and the owner may cover part of a loss."),
        meter("Wages against revenue", (100.0 - s.wage_pct as f32 * 100.0 / (s.limit as f32 * 1.5)).clamp(0.0, 100.0), format!("{}% (limit {}%)", s.wage_pct, s.limit)),
        facts(
            "This season so far",
            vec![
                fact("Revenue counted", market::money(revenue(&l))).tip("Gate, television, commercial, sponsorship and prize money."),
                fact("Wages", market::money(wages(&l))),
                fact(&loss_label, market::money(s.loss)).tone(if s.loss > s.allowed { "bad" } else { "" }),
                fact("Loss allowed", market::money(s.allowed)).tip("Rolling 3-season allowance (15% of revenue plus owner coverage, or the league's PSR cap)."),
                fact("Standing", standing).tone(if s.breach { "bad" } else if s.early { "" } else { "good" }),
                fact("Earlier breaches on record", career.extra.fairplay.strikes.to_string()),
            ],
        ),
    ];
    if s.breach && s.cash_safe {
        first.push(toned(
            "Cash-reserve shield active: strong liquid reserves cap any season-end sanction to a minor fine (no transfer embargo or points deduction).",
            "ok",
        ));
    }
    if let Some(d) = embargo(career) {
        first.push(toned(format!("Transfer embargo: the club cannot pay a transfer fee until {d}."), "bad"));
    }
    let ded = deduction(career, club);
    if ded > 0 {
        first.push(toned(format!("{ded} points have been deducted this season."), "bad"));
    }
    let next = next_deduction(career, club);
    if next > 0 {
        first.push(toned(format!("{next} points will be deducted next season."), "bad"));
    }
    first.push(facts(
        "Sanctions",
        vec![
            fact("Minor breach", "A fine scaled to revenue and excess loss (repeat breaches escalate)"),
            fact("Serious breach (or 2nd strike)", "A heavier fine and a transfer embargo until the end of the year"),
            fact("Extreme breach (or 3rd strike)", "Heavy fine, season-long transfer embargo and 3–12 points deducted"),
            fact("A clean season", "Clears one breach from the record"),
        ],
    ));
    let mut all_verdicts: Vec<&Verdict> = career
        .extra
        .fairplay
        .history
        .iter()
        .chain(career.extra.fairplay.ai_history.iter())
        .collect();
    all_verdicts.sort_by_key(|v| (std::cmp::Reverse(v.year), v.club != club, v.club));
    let hist: Vec<_> = all_verdicts
        .into_iter()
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
            let pts = deduction(career, id);
            let emb = club_embargo(career, id).is_some();
            let state_text = if pts > 0 {
                format!("-{pts} pts{}", if emb { ", embargo" } else { "" })
            } else if emb {
                "Transfer embargo".into()
            } else if st.early {
                "Too early".into()
            } else {
                st.severity.label().into()
            };
            let bad = st.breach || pts > 0 || emb;
            row(vec![
                ccell(world, id),
                cell(market::money(rev)),
                cell(format!("{pct}%")).tone(if pct > st.limit { "bad" } else { "" }),
                cell(state_text).tone(if bad { "bad" } else { "" }),
            ])
            .tone(if id == club { "good" } else { "" })
        })
        .collect();
    Page {
        title: "Financial rules".into(),
        intro: "The league's spending rules, where every club stands and what a breach costs.".into(),
        tabs: vec![
            tab("now", "This season", first).badge(badge(world, career)),
            tab(
                "league",
                "The division",
                vec![
                    note("Every club's wages against revenue and any active sanctions this season. Every club is judged at season end."),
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
