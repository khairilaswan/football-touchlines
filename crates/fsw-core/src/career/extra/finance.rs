//! Finances in depth: where the money comes from (television in three
//! parts, prize money from the league, the cups and continental football),
//! where it goes, bank loans and other debt, the club's credit rating, and
//! how the club stands against the league's financial rules.
//!
//! Television money is paid in three parts for every club: a weekly equal
//! share, a facility fee for each league match picked for live television,
//! and a merit payment by final league position. Together they come to
//! about what the old flat weekly payment did over a season.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::fairplay;
use crate::career::pages::{act, bar, bars, card, cards, ccell, cell, fact, facts, money_input, note, number, row, tab, table, toned, Block, Page};
use crate::career::{market, Career, Fixture, FixtureKind, Ledger};
use crate::date::Date;
use crate::matchsim::MatchOutcome;
use crate::model::{BankLoan, Id, World};

crate::knobs! {
    KNOBS in "finance", group "finance", section "Television, prize money and loans";
    /// Share of the weekly television money paid every week as the equal share; the rest pays facility fees and merit.
    pub TV_EQUAL_SHARE: f64 = 0.75;
    /// League matches picked for live television each matchday, per division.
    pub TV_PICKS: usize = 2;
    /// A facility fee is this many weeks of the club's weekly television money.
    pub FACILITY_WEEKS: f64 = 0.75;
    /// Prize money for winning a national cup tie in the first round; each round after is worth more.
    pub CUP_PRIZE: i64 = 25_000;
    /// Each cup round is worth this many times the one before.
    pub CUP_GROWTH: f64 = 1.6;
    /// Prize money for a win in the old two-competition continental format (a draw earns a third).
    pub CONTINENTAL_WIN: i64 = 600_000;
    /// Yearly interest on a bank loan for the best credit rating, percent.
    pub BASE_RATE: f64 = 4.0;
    /// Extra yearly interest for each step down the credit ratings, percent.
    pub RATE_STEP: f64 = 1.75;
    /// Corporation tax on a season's profit (income without the owner's money, less every cost).
    pub CORPORATION_TAX: f64 = 0.25;
    /// The most an owner puts into an overdrawn club in a month, as a share of the owner's wealth.
    pub OWNER_BACKING_MONTHLY: f64 = 0.01;
    /// The most a bank lends: this share of a season's revenue (best rating; less for worse).
    pub LEND_SHARE: f64 = 0.5;
    /// Monthly interest on an overdrawn balance, percent.
    pub OVERDRAFT_MONTHLY: f64 = 0.5;
    /// Fee for paying a loan off early, percent of what is left.
    pub EARLY_FEE: f64 = 2.0;
}

/// The career club's television and prize money this season, by part.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Money {
    #[serde(default)]
    pub year: i32,
    #[serde(default)]
    pub tv_equal: i64,
    #[serde(default)]
    pub tv_facility: i64,
    #[serde(default)]
    pub tv_merit: i64,
    #[serde(default)]
    pub televised: u16,
    #[serde(default)]
    pub cup_prize: i64,
    #[serde(default)]
    pub continental_prize: i64,
    #[serde(default)]
    pub league_prize: i64,
    #[serde(default)]
    pub overdraft_interest: i64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Finance {
    /// Television money held back for each club this season (merit and facility pots).
    #[serde(default)]
    pub held: BTreeMap<Id, i64>,
    #[serde(default)]
    pub mine: Money,
    /// Earlier seasons of the career club.
    #[serde(default)]
    pub past: Vec<Money>,
}

fn fresh_year(career: &mut Career) {
    let year = career.season.year;
    if career.extra.finance.mine.year != year {
        let old = std::mem::take(&mut career.extra.finance.mine);
        if old.year != 0 {
            career.extra.finance.past.push(old);
            if career.extra.finance.past.len() > 20 {
                career.extra.finance.past.remove(0);
            }
        }
        career.extra.finance.mine.year = year;
    }
}

/// The weekly television payment: the equal share now, the rest held back.
pub fn weekly_tv(career: &mut Career, club: Id, full: i64) -> i64 {
    let equal = (full as f64 * TV_EQUAL_SHARE()).round() as i64;
    *career.extra.finance.held.entry(club).or_insert(0) += full - equal;
    if club == career.club_id {
        fresh_year(career);
        career.extra.finance.mine.tv_equal += equal;
    }
    equal
}

fn weekly_full(world: &World, club: Id) -> i64 {
    let Some(c) = world.club(club) else { return 0 };
    crate::career::economy::tv_weekly(world, c.competition_id)
}

/// Whether a league match is one of the matchday's live television picks.
pub fn televised(world: &World, career: &Career, f: &Fixture) -> bool {
    if f.kind != FixtureKind::League {
        return false;
    }
    let rep = |id: Id| world.club(id).map(|c| u32::from(c.reputation)).unwrap_or(0);
    let mut day: Vec<&Fixture> =
        career.season.fixtures.iter().filter(|x| x.kind == FixtureKind::League && x.competition_id == f.competition_id && x.date == f.date).collect();
    day.sort_by(|a, b| (rep(b.home) + rep(b.away)).cmp(&(rep(a.home) + rep(a.away))).then(a.id.cmp(&b.id)));
    day.iter().take(TV_PICKS()).any(|x| x.id == f.id)
}

/// European prize money for a club (also counted on the career club's
/// money page).
pub(crate) fn continental_bonus(world: &mut World, career: &mut Career, club: Id, amount: i64) {
    if amount <= 0 {
        return;
    }
    crate::career::credit(world, career, club, amount, |l, v| l.prize += v);
    if club == career.club_id {
        fresh_year(career);
        career.extra.finance.mine.continental_prize += amount;
    }
}

/// After every competitive match: facility fees and cup prize money.
pub fn after_fixture(world: &mut World, career: &mut Career, f: &Fixture, o: &MatchOutcome) {
    if f.kind == FixtureKind::Friendly {
        return;
    }
    let me = career.club_id;
    if televised(world, career, f) {
        for club in [f.home, f.away] {
            // Paid out of the held-back money; what is left pays merit.
            let fee = ((weekly_full(world, club) as f64 * FACILITY_WEEKS()).round() as i64).max(0);
            crate::career::credit(world, career, club, fee, |l, v| l.tv += v);
            if let Some(h) = career.extra.finance.held.get_mut(&club) {
                *h = (*h - fee).max(0);
            }
            if club == me {
                fresh_year(career);
                career.extra.finance.mine.tv_facility += fee;
                career.extra.finance.mine.televised += 1;
            }
        }
    }
    if f.kind == FixtureKind::Cup || f.kind == FixtureKind::Playoff {
        let comp = world.competition(f.competition_id);
        let continental = comp.is_some_and(|c| c.is_continental());
        let euro = career.season.euro.iter().find(|c| c.competition_id == f.competition_id).map(|c| c.level);
        let super_cup = comp.is_some_and(|c| c.is_continental_super() && c.nation == crate::model::CONTINENTAL);
        if super_cup {
            if let Some(w) = o.winner() {
                let (win, lose) = crate::career::euro::SUPER_CUP_PRIZE;
                let (a, b) = if w == 0 { (f.home, f.away) } else { (f.away, f.home) };
                continental_bonus(world, career, a, win);
                continental_bonus(world, career, b, lose);
            }
        } else if continental {
            // League phase and knockout matches pay per win and draw;
            // qualifying pays a fixed sum for taking part.
            let (win, draw) = match euro {
                Some(_) if crate::career::euro::Stage::of_round(f.round).qualifying() => (0, 0),
                Some(level) => {
                    let p = crate::career::euro::prize(level);
                    (p.win, p.draw)
                }
                None => (CONTINENTAL_WIN(), CONTINENTAL_WIN() / 3),
            };
            let pay = match o.home_goals.cmp(&o.away_goals) {
                std::cmp::Ordering::Greater => vec![(f.home, win)],
                std::cmp::Ordering::Less => vec![(f.away, win)],
                std::cmp::Ordering::Equal => vec![(f.home, draw), (f.away, draw)],
            };
            for (club, amount) in pay {
                continental_bonus(world, career, club, amount);
            }
        } else if f.kind == FixtureKind::Cup && f.leg != 1 {
            if let Some(w) = o.winner() {
                let club = if w == 0 { f.home } else { f.away };
                let amount = (CUP_PRIZE() as f64 * CUP_GROWTH().powi(i32::from(f.round.min(10)))).round() as i64;
                crate::career::credit(world, career, club, amount, |l, v| l.prize += v);
                if club == me {
                    fresh_year(career);
                    career.extra.finance.mine.cup_prize += amount;
                }
            }
        }
    }
}

/// Merit payments by final position from what is left of the held-back
/// television money, league by league. Called on the season's last day.
pub fn season_end(world: &mut World, career: &mut Career) {
    if career.extra.finance.held.is_empty() {
        return;
    }
    let leagues: Vec<Id> = career.season.leagues.keys().copied().collect();
    let me = career.club_id;
    for comp in leagues {
        let order: Vec<Id> = career.table(comp).iter().map(|r| r.club_id).collect();
        let pot: i64 = order.iter().map(|c| career.extra.finance.held.get(c).copied().unwrap_or(0)).sum();
        let n = order.len() as i64;
        let weights: i64 = (1..=n).sum();
        for (i, &club) in order.iter().enumerate() {
            let amount = pot * (n - i as i64) / weights.max(1);
            crate::career::credit(world, career, club, amount, |l, v| l.tv += v);
            if club == me {
                fresh_year(career);
                career.extra.finance.mine.tv_merit += amount;
            }
        }
    }
    // The league prize is paid at the rollover; note what it will be.
    career.extra.finance.held.clear();
}

/// The career club's league prize money once the rollover has paid it.
pub fn note_league_prize(career: &mut Career, amount: i64) {
    fresh_year(career);
    career.extra.finance.mine.league_prize += amount;
}

/// Fast O(1) annual revenue estimate for a club (without scanning all players).
fn fast_annual_revenue(world: &World, career: &Career, c: &crate::model::Club) -> i64 {
    let tv = crate::career::economy::tv_weekly(world, c.competition_id);
    let comm = crate::career::commercial::weekly_for_club(world, c);
    let baseline = 52 * (tv + comm);
    let from_ledger = career.clubs.get(&c.id).map(|cs| fairplay::revenue(&cs.ledger)).unwrap_or(0);
    baseline.max(from_ledger).max(1_000_000)
}

/// First of the month: interest on an overdrawn balance, capped relative to
/// annual revenue so deep debt does not compound infinitely faster than a club
/// can possibly cut costs.
pub fn monthly(world: &mut World, career: &mut Career) {
    let rate = OVERDRAFT_MONTHLY() / 100.0;
    let me = career.club_id;
    let tv_by_comp: BTreeMap<Id, i64> = world.competitions.iter().map(|k| (k.id, crate::career::economy::tv_weekly(world, k.id))).collect();
    let scales = crate::career::economy::Scales::new(world);
    let mut charged = Vec::new();
    for c in world.clubs.iter_mut().filter(|c| c.finances.balance < 0) {
        let tv = tv_by_comp.get(&c.competition_id).copied().unwrap_or(0);
        let comm = crate::career::commercial::weekly_with(&scales, c, c.tier);
        let ledger_rev = career.clubs.get(&c.id).map(|cs| fairplay::revenue(&cs.ledger)).unwrap_or(0);
        let annual_rev = (52 * (tv + comm)).max(ledger_rev).max(1_000_000);
        // Cap monthly overdraft interest at 1.0% of annual revenue (12%/yr max).
        let max_interest = (annual_rev as f64 * 0.01).round() as i64;
        let interest = (((-c.finances.balance) as f64 * rate).round() as i64).min(max_interest);
        c.finances.balance -= interest;
        charged.push((c.id, interest));
    }
    for (club, interest) in charged {
        if let Some(cs) = career.clubs.get_mut(&club) {
            cs.ledger.loans += interest;
        }
        if club == me {
            fresh_year(career);
            career.extra.finance.mine.overdraft_interest += interest;
        }
    }
}

/// Season-end administration / CVA debt restructuring for deeply insolvent
/// clubs, preventing unrecoverable multi-hundred-million debt spirals.
pub fn check_insolvency(world: &mut World, career: &mut Career) {
    let year = career.season.year;
    let me = career.club_id;
    let at_club = career.seat.at_club();
    let mut restructured: Vec<(Id, String, u8, i64, i64)> = Vec::new();
    for idx in 0..world.clubs.len() {
        let balance = world.clubs[idx].finances.balance;
        if balance >= -30_000_000 {
            continue;
        }
        let rev = fast_annual_revenue(world, career, &world.clubs[idx]);
        let threshold = -((rev as f64 * 1.5).round() as i64).max(50_000_000);
        if balance >= threshold {
            continue;
        }
        // Restructure into a manageable CVA balance so wage-cutting clubs can recover.
        let target = -((rev as f64 * 0.20).round() as i64).min(10_000_000).max(0);
        let written_off = (target - balance).max(0);
        let c = &mut world.clubs[idx];
        c.finances.balance = target;
        c.finances.transfer_budget = 0;
        restructured.push((c.id, c.name.clone(), c.tier, written_off, target));
    }
    for (club, name, tier, written_off, new_balance) in restructured {
        // Administration costs at least 9 points next season; a bigger
        // deduction already handed down by the financial rules stands.
        let entry = career.extra.fairplay.next_deductions.entry(club).or_insert(0);
        *entry = (*entry).max(9);
        let until = Date::new(year + 1, 12, 31);
        if at_club && club == me {
            career.extra.fairplay.embargo_until = Some(career.extra.fairplay.embargo_until.map(|d| d.max(until)).unwrap_or(until));
            // Give the club a realistic path back once wages are brought in line.
            career.extra.fairplay.strikes = career.extra.fairplay.strikes.min(1);
            career.message(
                "Administrators",
                "Club enters administration & debt restructuring",
                format!(
                    "Mounting debt forced {name} into a creditors' voluntary arrangement. {} of debt has been restructured (new balance {}), transfer spending is frozen until {until}, and the club will start next season on -{} points.",
                    market::money(written_off),
                    market::money(new_balance),
                    career.extra.fairplay.next_deductions[&club],
                ),
            );
            crate::career::news::club_story(
                world,
                career,
                crate::career::news::Category::Club,
                &format!("{name} enter administration"),
                &format!(
                    "{name} have completed a debt restructuring after severe losses, taking a {}-point deduction for next season and a transfer fee freeze.",
                    career.extra.fairplay.next_deductions[&club]
                ),
                92,
            );
        } else {
            let prev = career.extra.fairplay.embargoes.get(&club).copied();
            career.extra.fairplay.embargoes.insert(club, prev.map(|d| d.max(until)).unwrap_or(until));
            if let Some(st) = career.extra.fairplay.ai_strikes.get_mut(&club) {
                *st = (*st).min(1);
            }
            if tier <= 2 {
                crate::career::news::club_story(
                    world,
                    career,
                    crate::career::news::Category::Club,
                    &format!("{name} enter administration"),
                    &format!(
                        "{name} have restructured their debts via administration and will start next season with a {}-point deduction.",
                        career.extra.fairplay.next_deductions[&club]
                    ),
                    82,
                );
            }
        }
    }
}

/// Corporation tax on the season's profit, for every club, through the
/// ledger: income (not counting the owner's money) less every cost. A club
/// that made a loss pays nothing. This replaces a hidden levy on big cash
/// piles: money is taken for a reason the books show.
pub fn corporation_tax(world: &mut World, career: &mut Career) {
    let me = career.club_id;
    let at_club = career.seat.at_club();
    let rate = CORPORATION_TAX();
    let mut due: Vec<(Id, i64, i64)> = Vec::new();
    for (&club, cs) in &career.clubs {
        let l = &cs.ledger;
        // FFP/PSR fines are statutory penalties and are not tax-deductible.
        let deductible_expenses = l.expenses() - l.tax - l.ffp_fines;
        let profit = l.income() - l.owner_funding - deductible_expenses;
        let tax = ((profit.max(0) as f64 * rate) as i64) / 1000 * 1000;
        if tax >= 10_000 {
            due.push((club, tax, profit));
        }
    }
    for (club, tax, profit) in due {
        crate::career::credit(world, career, club, -tax, |l, v| l.tax -= v);
        if at_club && club == me {
            career.message(
                "Finance director",
                "Corporation tax",
                format!(
                    "The club made a profit of {} this season, and {} of corporation tax ({:.0}%) has been paid on it.",
                    market::money(profit),
                    market::money(tax),
                    rate * 100.0
                ),
            );
        }
    }
}

/// Owners of other clubs cover overdrafts from their own wealth, as real
/// benefactors do: each month an owner pays in a share of the club's
/// overdraft that follows their willingness to invest, up to a small share
/// of their wealth. The money is owner funding in the ledger (outside the
/// fair-play revenue beyond its allowance), and the owner's wealth falls
/// by it. The player's own club is left to its board and owner talks.
pub fn owners_back_clubs(world: &mut World, career: &mut Career) {
    let me = career.club_id;
    let cap = OWNER_BACKING_MONTHLY();
    let mut paid: Vec<(Id, i64)> = Vec::new();
    for c in world.clubs.iter().filter(|c| c.id != me && c.finances.balance < 0 && !world.is_reserve_club(c.id)) {
        let Some(o) = world.owners.iter().find(|o| o.id == c.owner_id) else { continue };
        let willing = f64::from(o.willingness_to_invest) / 100.0;
        let amount = ((-c.finances.balance) as f64 * willing).min(o.wealth.max(0) as f64 * cap);
        let amount = (amount as i64) / 1000 * 1000;
        if amount >= 10_000 {
            paid.push((c.id, amount));
        }
    }
    for (club, amount) in paid {
        let owner_id = world.club(club).map(|c| c.owner_id);
        if let Some(o) = world.owners.iter_mut().find(|o| Some(o.id) == owner_id) {
            o.wealth -= amount;
        }
        crate::career::credit(world, career, club, amount, |l, v| l.owner_funding += v);
    }
}

// ------------------------------------------------------------ credit

/// Revenue over a season so far, scaled up to a full season.
fn season_revenue(world: &World, career: &Career, club: Id) -> i64 {
    let l = career.clubs.get(&club).map(|c| c.ledger.clone()).unwrap_or_default();
    let start = Date::new(career.season.year, 7, 1);
    let weeks = (start.days_until(career.date) / 7).clamp(4, 52);
    let so_far = fairplay::revenue(&l);
    let last = career.history.last().map(|h| fairplay::revenue(&h.ledger)).unwrap_or(0);
    let projected = so_far * 52 / weeks;
    // Early in a first season there is little to go on: estimate a year from
    // the central TV money, commercial income and what the club pays out.
    let estimate = world
        .club(club)
        .map(|c| {
            let tv = crate::career::economy::tv_weekly(world, c.competition_id);
            let commercial = crate::career::commercial::weekly_for_club(world, c);
            let (pw, sw) = market::weekly_wages(world, club);
            (52 * (tv + commercial)).max((pw + sw) * 52 * 9 / 10)
        })
        .unwrap_or(0);
    projected.max(last).max(estimate).max(1)
}

/// Credit rating, 0 (best) to 4 (worst), with its letter and a line.
pub fn rating(world: &World, career: &Career, club: Id) -> (u8, &'static str, &'static str) {
    let Some(c) = world.club(club) else { return (4, "D", "Unknown") };
    let revenue = season_revenue(world, career, club) as f64;
    let debt = c.finances.total_debt() as f64;
    let ratio = debt / revenue;
    let mut score: u8 = if ratio < 0.15 {
        0
    } else if ratio < 0.4 {
        1
    } else if ratio < 0.8 {
        2
    } else if ratio < 1.5 {
        3
    } else {
        4
    };
    if c.finances.balance < 0 {
        score += 1;
    }
    if world.owner(c.owner_id).is_some_and(|o| o.financial_resources() >= 70) {
        score = score.saturating_sub(1);
    }
    match score.min(4) {
        0 => (0, "A", "Excellent: the banks lend freely at their best rate."),
        1 => (1, "B", "Good: loans are easy to get at a fair rate."),
        2 => (2, "C", "Fair: banks lend, but they charge for the risk."),
        3 => (3, "D", "Poor: only small loans, at a high rate."),
        _ => (4, "E", "Very poor: no bank will lend to the club."),
    }
}

/// What the banks will offer: (lender, most they lend, yearly rate).
pub fn offers(world: &World, career: &Career, club: Id) -> Vec<(&'static str, i64, f64)> {
    let (r, _, _) = rating(world, career, club);
    if r >= 4 {
        return Vec::new();
    }
    let revenue = season_revenue(world, career, club) as f64;
    let owed: i64 = world.club(club).map(|c| c.finances.loans.iter().map(|l| l.remaining).sum()).unwrap_or(0);
    let cap = ((revenue * LEND_SHARE() * (1.0 - f64::from(r) * 0.22)) as i64 - owed).max(0);
    let rate = BASE_RATE() + RATE_STEP() * f64::from(r);
    let round = |v: f64| ((v / 10_000.0).round() as i64) * 10_000;
    vec![
        ("Northgate Bank", round(cap as f64), rate),
        ("Albion Mutual", round(cap as f64 * 0.6), rate - 0.5),
        ("Harbour Capital", round(cap as f64 * 1.2), rate + 1.5),
    ]
    .into_iter()
    .filter(|o| o.1 > 0)
    .collect()
}

pub(crate) fn monthly_payment(amount: i64, rate: f64, years: i64) -> i64 {
    let n = (years * 12) as f64;
    let i = rate / 1200.0;
    if i <= 0.0 {
        return (amount as f64 / n).ceil() as i64;
    }
    (amount as f64 * i / (1.0 - (1.0 + i).powf(-n))).ceil() as i64
}

fn can_borrow(career: &Career) -> Option<String> {
    if career.sacked {
        return Some("This career is over.".into());
    }
    if !(career.seat.owner || career.seat.director) {
        return Some("The owner or director decides on loans; as manager you can ask the board for budget.".into());
    }
    None
}

// ------------------------------------------------------------ page

fn ledger(career: &Career) -> Ledger {
    career.clubs.get(&career.club_id).map(|c| c.ledger.clone()).unwrap_or_default()
}

fn tone_of(v: i64) -> &'static str {
    if v < 0 {
        "bad"
    } else {
        "good"
    }
}

pub fn page(world: &World, career: &Career) -> Page {
    let club = career.club_id;
    let Some(c) = world.club(club) else { return Page::default() };
    let l = ledger(career);
    let m = if career.extra.finance.mine.year == career.season.year { career.extra.finance.mine.clone() } else { Money::default() };
    let (_, letter, line) = rating(world, career, club);
    let net = l.income() - l.expenses();
    let wages = market::weekly_wages(world, club);

    // ---- overview
    let visuals = crate::career::statlab::hub::visuals::page(world, career, "finances", &serde_json::Value::Null).unwrap_or_default();
    let mut overview: Vec<Block> =
        vec![
            cards(
                "",
                vec![
                    card(
                        "In the bank",
                        market::money(c.finances.balance),
                        if c.finances.balance < 0 { "Overdrawn: interest is charged monthly" } else { "Cash at hand" },
                    )
                    .tone(tone_of(c.finances.balance)),
                    card("Season so far", market::money(net), format!("{} in, {} out", market::money(l.income()), market::money(l.expenses())))
                        .tone(tone_of(net)),
                    card("Debt", market::money(c.finances.total_debt()), format!("{} bank loans", c.finances.loans.len()))
                        .tone(if c.finances.total_debt() > 0 { "ok" } else { "good" }),
                    card("Credit rating", letter, line),
                ],
            ),
            facts(
                "Budgets",
                vec![
                    fact("Transfer budget", market::money(c.finances.transfer_budget)),
                    fact("Wage budget", format!("{} a week", market::money(c.finances.wage_budget_weekly))),
                    fact("Wages paid", format!("{} a week", market::money(wages.0 + wages.1))).tone(if wages.0 + wages.1 > c.finances.wage_budget_weekly {
                        "bad"
                    } else {
                        ""
                    }),
                ],
            ),
            bars(
                "Income this season",
                vec![
                    bar("Match day (gate)", l.gate as f64, market::money(l.gate)),
                    bar("Television", l.tv as f64, market::money(l.tv)),
                    bar("Commercial", l.commercial as f64, market::money(l.commercial)),
                    bar("Sponsorship", l.sponsorship as f64, market::money(l.sponsorship)),
                    bar("Prize money", l.prize as f64, market::money(l.prize)),
                    bar("Owner funding", l.owner_funding as f64, market::money(l.owner_funding)),
                    bar("Players sold", l.transfers_in as f64, market::money(l.transfers_in)),
                    bar("Player fines", l.fines as f64, market::money(l.fines)),
                ]
                .into_iter()
                .map(|b| b.tone("good"))
                .collect(),
            ),
            bars(
                "Spending this season",
                vec![
                    bar("Player wages", l.player_wages as f64, market::money(l.player_wages)),
                    bar("Staff wages", l.staff_wages as f64, market::money(l.staff_wages)),
                    bar("Players bought", l.transfers_out as f64, market::money(l.transfers_out)),
                    bar("Fees and bonuses", l.fees_and_bonuses as f64, market::money(l.fees_and_bonuses)),
                    bar("Academy", l.academy as f64, market::money(l.academy)),
                    bar("Facilities", l.facilities as f64, market::money(l.facilities)),
                    bar("Loan interest and fees", l.loans as f64, market::money(l.loans)),
                    bar("Debt principal repaid", l.loan_principal as f64, market::money(l.loan_principal)),
                    bar("Scouting", l.scouting as f64, market::money(l.scouting)),
                    bar("Financial rules fines", l.ffp_fines as f64, market::money(l.ffp_fines)),
                    bar("Tax", l.tax as f64, market::money(l.tax)),
                ]
                .into_iter()
                .map(|b| b.tone("bad"))
                .collect(),
            ),
        ];
    // The money flow and the budget bars sit under the headline cards.
    for (i, p) in visuals.into_iter().enumerate() {
        overview.insert(1 + i, crate::career::pages::chart(p));
    }

    // ---- television and prize money
    let full = weekly_full(world, club);
    let held = career.extra.finance.held.get(&club).copied().unwrap_or(0);
    let comp = c.competition_id;
    let table_now = career.table(comp);
    let n = table_now.len().max(1) as i64;
    let pos = table_now.iter().position(|r| r.club_id == club).map(|i| i as i64).unwrap_or(n / 2);
    let weights: i64 = (1..=n).sum();
    let league_pot: i64 = table_now.iter().map(|r| career.extra.finance.held.get(&r.club_id).copied().unwrap_or(0)).sum();
    let merit_now = league_pot * (n - pos) / weights.max(1);
    let prize_pot = crate::career::economy::prize_pot(world, comp);
    let prize_now = prize_pot * (n - pos) / weights.max(1);
    let upcoming: Vec<_> = career
        .season
        .fixtures
        .iter()
        .filter(|f| f.result.is_none() && (f.home == club || f.away == club) && f.kind == FixtureKind::League)
        .take(10)
        .map(|f| {
            let tv = televised(world, career, f);
            row(vec![
                cell(crate::talk::day_text(f.date)),
                ccell(world, if f.home == club { f.away } else { f.home }),
                cell(if f.home == club { "Home" } else { "Away" }),
                cell(if tv { "Live on television" } else { "-" }).tone(if tv { "good" } else { "" }),
            ])
        })
        .collect();
    let income: Vec<Block> = vec![
        note(format!(
            "Television money comes in three parts: an equal share paid every week ({}% of the deal), a facility fee whenever one of your league matches is picked for live television ({} matches a round in your division), and a merit payment by final league position when the season ends.",
            (TV_EQUAL_SHARE() * 100.0).round(),
            TV_PICKS()
        )),
        cards(
            "Television this season",
            vec![
                card("Equal share", market::money(m.tv_equal), format!("{} a week", market::money((full as f64 * TV_EQUAL_SHARE()).round() as i64))),
                card("Facility fees", market::money(m.tv_facility), format!("{} live matches so far", m.televised)),
                card("Merit payment", if m.tv_merit > 0 { market::money(m.tv_merit) } else { format!("About {}", market::money(merit_now)) }, if m.tv_merit > 0 { "Paid".to_string() } else { format!("If you finish {}", crate::career::ordinal(pos as u8 + 1)) }),
                card("Held back so far", market::money(held), "Pays facility fees and merit"),
            ],
        ),
        cards(
            "Prize money this season",
            vec![
                card("League prize", if m.league_prize > 0 { market::money(m.league_prize) } else { format!("About {}", market::money(prize_now)) }, format!("Pot of {} shared by position", market::money(prize_pot))),
                card("Cups", market::money(m.cup_prize), format!("From {} for a first-round win, rising each round", market::money(CUP_PRIZE()))),
                card("Europe", market::money(m.continental_prize), "League phase places, wins, draws, rounds reached and final placings".to_string()),
            ],
        ),
        table("Your next league matches", &["Date", "Opponent", "Venue", "Television"], upcoming, "No league matches left this season."),
    ];

    // ---- loans and debt
    let off = can_borrow(career);
    let loan_rows: Vec<_> = c
        .finances
        .loans
        .iter()
        .enumerate()
        .map(|(i, ln)| {
            let fee = (ln.remaining as f64 * EARLY_FEE() / 100.0).round() as i64;
            row(vec![
                cell(ln.lender.clone()),
                cell(market::money(ln.borrowed)),
                cell(market::money(ln.remaining)),
                cell(format!("{:.1}%", ln.interest_pct)),
                cell(format!("{} a month", market::money(ln.monthly_repayment))),
                cell(crate::talk::day_text(ln.ends)),
            ])
            .act(
                act("Pay off", "repay")
                    .arg("loan", i as i64)
                    .confirm(format!(
                        "Pay off the loan from {} now? It costs {} plus an early repayment fee of {}.",
                        ln.lender,
                        market::money(ln.remaining),
                        market::money(fee)
                    ))
                    .off(off.clone().or_else(|| (c.finances.balance < ln.remaining + fee).then(|| "Not enough money in the bank.".to_string()))),
            )
        })
        .collect();
    let offer_rows: Vec<_> = offers(world, career, club)
        .into_iter()
        .map(|(lender, most, rate)| {
            row(vec![cell(lender), cell(market::money(most)), cell(format!("{rate:.1}%")), cell("1 to 10 years")]).act(
                act("Borrow", "borrow")
                    .arg("lender", lender)
                    .input(money_input("amount", &format!("Amount (up to {})", market::money(most)), (most / 2 / 10_000) * 10_000))
                    .input(number("years", "Years to repay", 5, 1, 10))
                    .off(off.clone())
                    .primary(),
            )
        })
        .collect();
    let mut loans_tab: Vec<Block> = vec![
        facts(
            "What the club owes",
            vec![
                fact("Bank loans", market::money(c.finances.loans.iter().map(|l| l.remaining).sum::<i64>())),
                fact("Other debt", market::money(c.finances.debt)).tip("Owed to the owner, the tax office or suppliers."),
                fact("Monthly repayments", market::money(c.finances.loans.iter().map(|l| l.monthly_repayment).sum::<i64>())),
                fact("Credit rating", format!("{letter}: {line}")),
            ],
        ),
        table("Bank loans", &["Lender", "Borrowed", "Still owed", "Interest", "Repayment", "Ends"], loan_rows, "The club has no bank loans."),
        table("What the banks will lend", &["Lender", "Up to", "Yearly interest", "Term"], offer_rows, "No bank will lend to the club at the moment."),
    ];
    if c.finances.debt > 0 {
        loans_tab.push(crate::career::pages::actions(
            "Other debt",
            vec![act("Pay down other debt", "pay_debt")
                .input(money_input("amount", "Amount", c.finances.debt.min(c.finances.balance.max(0))))
                .off(off.clone())],
        ));
    }
    loans_tab.push(note(format!(
        "Loans are repaid on the first of each month, interest included. An overdrawn balance costs {}% a month. Only the owner or a director can borrow.",
        OVERDRAFT_MONTHLY()
    )));

    // ---- financial rules
    let s = fairplay::status(world, career, club);
    let mut rules = vec![
        toned(
            if s.early {
                "Too early in the season to judge the club against the financial rules.".to_string()
            } else if s.breach {
                "On course to break the financial rules this season.".to_string()
            } else {
                "Within the financial rules.".to_string()
            },
            if s.breach {
                "bad"
            } else if s.early {
                ""
            } else {
                "good"
            },
        ),
        facts(
            "The tests",
            vec![
                fact("Wages against revenue", format!("{}% (limit {}%)", s.wage_pct, s.limit)).tone(if s.wage_pct > s.limit { "bad" } else { "good" }),
                fact("Loss counted", market::money(s.loss)).tone(if s.loss > s.allowed { "bad" } else { "" }),
                fact("Loss allowed", market::money(s.allowed)),
                fact("Earlier breaches", career.extra.fairplay.strikes.to_string()),
            ],
        ),
        note("The full rules, the sanctions and every club's standing are on the Financial rules screen."),
    ];
    if let Some(d) = fairplay::embargo(career) {
        rules.push(toned(format!("Transfer embargo until {d}."), "bad"));
    }

    // ---- history
    let mut hist_rows: Vec<_> = career
        .chronicle
        .finances
        .get(&club)
        .map(|v| {
            v.iter()
                .rev()
                .map(|y| {
                    row(vec![
                        cell(format!("{}/{:02}", y.year, (y.year + 1) % 100)),
                        cell(market::money(y.income)),
                        cell(market::money(y.expenses)),
                        cell(market::money(y.income - y.expenses)).tone(tone_of(y.income - y.expenses)),
                        cell(market::money(y.balance)),
                        cell(market::money(y.debt)),
                    ])
                })
                .collect()
        })
        .unwrap_or_default();
    hist_rows.truncate(15);
    let tv_hist: Vec<_> = career
        .extra
        .finance
        .past
        .iter()
        .rev()
        .map(|p| {
            row(vec![
                cell(format!("{}/{:02}", p.year, (p.year + 1) % 100)),
                cell(market::money(p.tv_equal + p.tv_facility + p.tv_merit)),
                cell(p.televised.to_string()),
                cell(market::money(p.league_prize + p.cup_prize + p.continental_prize)),
            ])
        })
        .collect();
    let history = vec![
        table("Season by season", &["Season", "Income", "Spending", "Result", "Bank at the end", "Debt"], hist_rows, "No season has finished yet."),
        table("Television and prizes", &["Season", "Television", "Live matches", "Prize money"], tv_hist, "No season has finished yet."),
    ];

    Page {
        key: "finances".into(),
        title: "Finances".into(),
        intro: "The club's money: income and spending, television and prize money, loans and debt, the credit rating and the financial rules.".into(),
        tabs: vec![
            tab("overview", "Overview", overview),
            tab("income", "Television and prizes", income),
            tab("loans", "Loans and debt", loans_tab),
            tab("rules", "Financial rules", rules),
            tab("history", "History", history),
        ],
    }
}

pub fn run(world: &mut World, career: &mut Career, command: &str, args: &Value) -> Result<String, String> {
    if let Some(why) = can_borrow(career) {
        return Err(why);
    }
    let club = career.club_id;
    match command {
        "borrow" => {
            let lender = crate::career::pages::arg_str(args, "lender")?.to_string();
            let amount = crate::career::pages::arg_i64(args, "amount")?;
            let years = crate::career::pages::arg_i64(args, "years")?.clamp(1, 10);
            let (name, most, rate) = offers(world, career, club).into_iter().find(|o| o.0 == lender).ok_or("That bank is not offering a loan.")?;
            if amount <= 0 {
                return Err("Borrow a positive amount.".into());
            }
            if amount > most {
                return Err(format!("{name} lends at most {}.", market::money(most)));
            }
            let monthly = monthly_payment(amount, rate, years);
            let today = career.date;
            let c = world.clubs.iter_mut().find(|c| c.id == club).ok_or("unknown club")?;
            c.finances.balance += amount;
            c.finances.loans.push(BankLoan {
                lender: name.to_string(),
                borrowed: amount,
                remaining: amount,
                interest_pct: rate as f32,
                monthly_repayment: monthly,
                taken: today,
                ends: today.add_days(years * 365),
            });
            Ok(format!("{name} lends the club {} at {rate:.1}% over {years} years: {} a month.", market::money(amount), market::money(monthly)))
        }
        "repay" => {
            let i = crate::career::pages::arg_i64(args, "loan")? as usize;
            let c = world.clubs.iter_mut().find(|c| c.id == club).ok_or("unknown club")?;
            let ln = c.finances.loans.get(i).cloned().ok_or("No such loan.")?;
            let fee = (ln.remaining as f64 * EARLY_FEE() / 100.0).round() as i64;
            if c.finances.balance < ln.remaining + fee {
                return Err("Not enough money in the bank.".into());
            }
            c.finances.balance -= ln.remaining + fee;
            c.finances.loans.remove(i);
            if let Some(cs) = career.clubs.get_mut(&club) {
                cs.ledger.loans += fee;
                cs.ledger.loan_principal += ln.remaining;
            }
            Ok(format!("The loan from {} is paid off ({} with the fee).", ln.lender, market::money(ln.remaining + fee)))
        }
        "pay_debt" => {
            let amount = crate::career::pages::arg_i64(args, "amount")?;
            let c = world.clubs.iter_mut().find(|c| c.id == club).ok_or("unknown club")?;
            let amount = amount.min(c.finances.debt).min(c.finances.balance.max(0));
            if amount <= 0 {
                return Err("Nothing to pay (no debt, or no money in the bank).".into());
            }
            c.finances.balance -= amount;
            c.finances.debt -= amount;
            if let Some(cs) = career.clubs.get_mut(&club) {
                cs.ledger.loan_principal += amount;
            }
            Ok(format!("{} of the club's debt is paid.", market::money(amount)))
        }
        _ => Err(format!("The finances page has no command {command}.")),
    }
}
