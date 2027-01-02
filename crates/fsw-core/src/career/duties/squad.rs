//! The director's side: the three-year squad plan with its gap warnings,
//! bids for shortlisted players, selling surplus players, loans (placing
//! and recalling), registration and default clauses with buy-backs.

use serde::{Deserialize, Serialize};

use crate::career::market::{self, Offer, Role, Stage};
use crate::career::{extra, Career};
use crate::date::Date;
use crate::model::{Id, Player, Position, SquadRole, World};

use super::{delegated, holder, holder_name, log, profile, Action, Duty, Job};

crate::knobs! {
    KNOBS in "duties.squad", group "club", section "Delegation: squad planning and the market";
    /// A player counts towards the plan when his projected ability is within this of the first eleven's level.
    pub SQUAD_MARGIN: f64 = 8.0;
    /// Share of the gap to potential a young player closes each year.
    pub GROWTH: f64 = 0.35;
    /// Ability lost each year past 30.
    pub DECLINE: f64 = 2.0;
    /// Opening bid as a share of the asking price: cautious, balanced, bold.
    pub BID_SHARE: [f64; 3] = [0.85, 0.95, 1.05] => labels ["Cautious", "Balanced", "Bold"];
    /// How much a mistaken bid overpays.
    pub OVERPAY: f64 = 1.2;
    /// Most bids a week.
    pub BIDS_A_WEEK: usize = 2;
    /// Years a buy-back clause runs.
    pub BUY_BACK_YEARS: i32 = 2;
}

/// A buy-back clause on a player the club sold.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BuyBack {
    pub player_id: Id,
    pub name: String,
    pub club_id: Id,
    pub price: i64,
    pub until: Date,
}

/// The parts of the squad the plan counts, with how many each needs.
pub const GROUPS: [(&str, &str, &[Position], u8); 6] = [
    ("gk", "Goalkeepers", &[Position::GK], 2),
    ("cb", "Centre-backs", &[Position::CB], 4),
    ("fb", "Full-backs", &[Position::LB, Position::RB], 4),
    ("mid", "Central midfield", &[Position::DM, Position::CM], 5),
    ("wide", "Wide and attacking midfield", &[Position::AM, Position::LW, Position::RW], 4),
    ("st", "Strikers", &[Position::ST], 3),
];

#[derive(Debug, Clone, Serialize)]
pub struct PlanPlayer {
    pub id: Id,
    pub name: String,
    pub position: Position,
    pub age: u32,
    /// Projected ability that season.
    pub ability: u8,
    /// "Contract ends", "Ageing", "Prospect", "On loan" or "".
    pub flag: String,
    /// Counts towards the need.
    pub counts: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct PlanCell {
    pub players: Vec<PlanPlayer>,
    pub good: u8,
    pub need: u8,
    /// "ok", "thin" (one short) or "short".
    pub status: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct PlanRow {
    pub key: String,
    pub label: String,
    pub need: u8,
    pub seasons: Vec<PlanCell>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Gap {
    pub season: String,
    pub group: String,
    pub short: u8,
    pub why: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct PlanView {
    pub seasons: Vec<String>,
    pub level: u8,
    pub rows: Vec<PlanRow>,
    pub gaps: Vec<Gap>,
    pub who: String,
    pub delegated: bool,
    pub buy_backs: Vec<BuyBack>,
}

fn season_label(year: i32) -> String {
    format!("{}/{:02}", year, (year + 1) % 100)
}

fn group_of(pos: Position) -> usize {
    GROUPS.iter().position(|g| g.2.contains(&pos)).unwrap_or(3)
}

/// The depth chart for this season and the next two.
pub fn plan(world: &World, career: &Career) -> PlanView {
    let club = career.club_id;
    let year = career.season.year;
    let level = market::first_eleven_level(world, club);
    let mut rows: Vec<PlanRow> =
        GROUPS.iter().map(|(k, l, _, need)| PlanRow { key: k.to_string(), label: l.to_string(), need: *need, seasons: Vec::new() }).collect();
    let mine: Vec<&Player> = world
        .players
        .iter()
        .filter(|p| p.club_id == Some(club) || p.loan.as_ref().is_some_and(|l| l.parent_id == club && p.club_id != Some(club)))
        .filter(|p| !(p.loan.is_some() && p.club_id == Some(club) && p.loan.as_ref().is_some_and(|l| l.parent_id != club)))
        .collect();
    let mut gaps = Vec::new();
    for n in 0..3i32 {
        let start = Date::new(year + n, 7, 1);
        let mut cells: Vec<Vec<PlanPlayer>> = vec![Vec::new(); GROUPS.len()];
        for p in &mine {
            let expires = p.contract.as_ref().map(|c| c.expires);
            // Gone by then: the contract ends before the season starts.
            if n > 0 && expires.is_none_or(|e| e < start) {
                continue;
            }
            let age = p.person.birth_date.age_on(start);
            if p.squad == SquadRole::Youth && age < 18 {
                continue;
            }
            let a = f64::from(p.ability);
            let pot = f64::from(p.hidden.potential.max(p.ability));
            let years = f64::from(n);
            let proj = if age <= 23 {
                a + (pot - a) * (years * GROWTH()).min(1.0)
            } else if age > 30 {
                a - DECLINE() * f64::from((age - 30).min(n as u32))
            } else {
                a
            };
            let season_end = Date::new(year + n + 1, 6, 30);
            let flag = if p.club_id != Some(club) {
                "On loan"
            } else if expires.is_some_and(|e| e <= season_end) {
                "Contract ends"
            } else if age >= 32 {
                "Ageing"
            } else if age <= 21 && pot > a + 8.0 {
                "Prospect"
            } else {
                ""
            };
            let counts = proj >= level - SQUAD_MARGIN();
            cells[group_of(p.position)].push(PlanPlayer {
                id: p.id,
                name: p.person.full_name(),
                position: p.position,
                age,
                ability: proj.round().clamp(1.0, 99.0) as u8,
                flag: flag.into(),
                counts,
            });
        }
        for (g, mut players) in cells.into_iter().enumerate() {
            players.sort_by_key(|x| (std::cmp::Reverse(x.ability), x.id));
            let need = GROUPS[g].3;
            let good = players.iter().filter(|x| x.counts).count() as u8;
            let status = if good >= need {
                "ok"
            } else if good + 1 == need {
                "thin"
            } else {
                "short"
            };
            if good < need && n > 0 {
                let ending: Vec<String> = rows[g]
                    .seasons
                    .last()
                    .map(|c: &PlanCell| c.players.iter().filter(|x| x.flag == "Contract ends").map(|x| x.name.clone()).collect())
                    .unwrap_or_default();
                let why =
                    if !ending.is_empty() { format!("{} out of contract", ending.join(", ")) } else { "not enough players good enough as they age".into() };
                gaps.push(Gap { season: season_label(year + n), group: GROUPS[g].1.into(), short: need - good, why });
            }
            rows[g].seasons.push(PlanCell { players, good, need, status: status.into() });
        }
    }
    let h = holder(career, Duty::SquadPlan);
    PlanView {
        seasons: (0..3).map(|n| season_label(year + n)).collect(),
        level: level.round().clamp(1.0, 99.0) as u8,
        rows,
        gaps,
        who: holder_name(world, career, h),
        delegated: delegated(career, Duty::SquadPlan),
        buy_backs: career.duties.buy_backs.clone(),
    }
}

pub(crate) fn daily(world: &mut World, career: &mut Career) {
    if !career.seat.trades() {
        return;
    }
    let today = career.date;
    let window = market::window_closes_now(career).is_some();
    if today.day == 1 && delegated(career, Duty::SquadPlan) {
        plan_warnings(world, career);
    }
    if window && today.weekday() == 1 && delegated(career, Duty::TransferBids) {
        bids(world, career);
    }
    if delegated(career, Duty::TransferBids) {
        talks(world, career);
    }
    if window && today.weekday() == 3 && delegated(career, Duty::SellSurplus) {
        surplus(world, career);
    }
    if today.day == 15 && delegated(career, Duty::LoanListing) {
        loan_watch(world, career);
    }
    if today.weekday() == 5 && delegated(career, Duty::Registration) {
        registration(world, career);
    }
    career.duties.buy_backs.retain(|b| b.until >= today && world.player(b.player_id).is_some_and(|p| p.club_id == Some(b.club_id)));
}

fn plan_warnings(world: &mut World, career: &mut Career) {
    let v = plan(world, career);
    if v.gaps.is_empty() {
        return;
    }
    let h = holder(career, Duty::SquadPlan);
    let who = holder_name(world, career, h);
    let lines: Vec<String> = v.gaps.iter().map(|g| format!("{}: {} short of {} ({})", g.season, g.short, g.group.to_lowercase(), g.why)).collect();
    let key = format!("plan-{}", lines.join("|"));
    if career.duties.done.contains(&key) {
        return;
    }
    career.duties.done.retain(|k| !k.starts_with("plan-"));
    career.duties.done.insert(key);
    career.message(
        &who,
        "The squad plan: gaps ahead",
        format!("Looking at the next three seasons:\n{}\n\nThe full depth chart is on the Responsibilities screen, under Squad plan.", lines.join("\n")),
    );
    log(career, Duty::SquadPlan, &who, format!("Warned you about {} gaps in the squad plan.", v.gaps.len()));
    if !profile::on(career, Duty::SquadPlan, "needs") {
        return;
    }
    let next = &v.seasons[1];
    let budget = market::available_transfer_budget(world, career, career.club_id).max(0);
    for g in v.gaps.iter().filter(|g| &g.season == next) {
        let Some((_, _, positions, _)) = GROUPS.iter().find(|x| x.1 == g.group) else { continue };
        let pos = positions[0];
        if career.extra.deals.needs.iter().any(|n| n.position == pos) {
            continue;
        }
        let job = Job::new(
            Duty::SquadPlan,
            format!("Add {} to the recruitment list", g.group.to_lowercase()),
            format!("We will be {} short of {} in {} ({}).", g.short, g.group.to_lowercase(), g.season, g.why),
            Action::Need { position: pos, max_age: 27, max_fee: budget },
        );
        super::act_job(world, career, job);
    }
}

/// How good a player looks to the club: what its scouts have seen of him,
/// with a youngster's promise counting for half.
fn rating(world: &World, career: &Career, p: &Player) -> i32 {
    let mid = |(lo, hi): (u8, u8)| (i32::from(lo) + i32::from(hi)) / 2;
    let (lo, hi, pot) = market::known_ability(world, career, p);
    let now = mid((lo, hi));
    match pot {
        Some(pot) if world.age(&p.person) <= 21 => (now + mid(pot).max(now)) / 2,
        _ => now,
    }
}

/// Whether the squad has a place for a player: his part of it is short and
/// he is good enough to count, or he would be in the better half of it.
/// Players on their way in are counted. Returns whether it is short.
fn place(world: &World, career: &Career, p: &Player) -> Option<bool> {
    let club = career.club_id;
    let group = group_of(p.position);
    let need = usize::from(GROUPS[group].3);
    let coming = career.market.deals.iter().filter(|d| d.open() && d.to == club && d.player_id != p.id).filter_map(|d| world.player(d.player_id));
    let ours: Vec<i32> = world
        .squad(club)
        .filter(|q| q.squad == SquadRole::Senior && q.loan.is_none())
        .chain(coming)
        .filter(|q| group_of(q.position) == group)
        .map(|q| rating(world, career, q))
        .collect();
    let his = rating(world, career, p);
    let short = ours.len() < need && f64::from(his) >= market::first_eleven_level(world, club) - SQUAD_MARGIN();
    let better = ours.iter().filter(|r| **r >= his).count() < need.div_ceil(2);
    (short || better).then_some(short)
}

/// A shortlisted player staff would bid for now, or why not.
fn target(world: &World, career: &Career, p: &Player) -> Result<(bool, market::Target), String> {
    let short = place(world, career, p).ok_or("we have better players in his position, so there is no place for him.")?;
    let t = market::size_up(world, career, p)?;
    // Haggling brings a price down a little, not a lot.
    if t.price > 0 && t.ceiling < t.price * 94 / 100 {
        let from = p.club_id.and_then(|c| world.club(c)).map(|c| c.short_name.clone()).unwrap_or_default();
        return Err(format!("{from} want about {}, and I would not go above {}.", market::money(t.price), market::money(t.ceiling)));
    }
    Ok((short, t))
}

fn bids(world: &mut World, career: &mut Career) {
    let club = career.club_id;
    let year = career.season.year;
    let share = BID_SHARE()[profile::risk(career, Duty::TransferBids).index()];
    let mut picks = Vec::new();
    let mut left = Vec::new();
    for id in career.market.shortlist.clone() {
        let Some(p) = world.player(id) else { continue };
        if p.club_id == Some(club) || career.market.deals.iter().any(|d| d.open() && d.player_id == id && d.to == club) {
            continue;
        }
        if career.duties.done.contains(&format!("bid-{id}-{year}")) {
            continue;
        }
        match target(world, career, p) {
            Ok((short, _)) => {
                let priority = career.market.shortlists.entries.get(&id).map(|e| e.priority).unwrap_or_default();
                picks.push((priority as u8, !short, std::cmp::Reverse(rating(world, career, p)), id));
            }
            Err(why) => {
                if career.duties.done.insert(format!("left-{id}-{year}")) {
                    left.push(format!("{}: {why}", p.person.full_name()));
                }
            }
        }
    }
    // Your priorities first, then where the squad is short, then the best.
    picks.sort_unstable();
    let mut made = 0;
    for (.., id) in picks {
        if made >= BIDS_A_WEEK() {
            break;
        }
        let Some(p) = world.player(id).cloned() else { continue };
        // Looked at again: the bid before this one may have taken his place.
        let Ok((_, t)) = target(world, career, &p) else { continue };
        let fee = if t.price == 0 {
            0
        } else {
            let opening = market::round_fee(t.price as f64 * share).min(t.ceiling);
            t.clause.filter(|c| *c <= opening).unwrap_or(opening)
        };
        let running: i64 = career
            .market
            .deals
            .iter()
            .filter(|d| d.to == club && matches!(d.stage, Stage::ClubTalks | Stage::PersonalTerms))
            .map(|d| d.offer.fee)
            .sum();
        let left_budget = (market::available_transfer_budget(world, career, club) - running).max(0);
        let most = profile::spend(world, career, Duty::TransferBids).unwrap_or(i64::MAX).min(left_budget * 88 / 100);
        let over = if fee > 0 { market::round_fee(t.price as f64 * share * OVERPAY()).min(most) } else { 0 };
        let from = p.club_id.and_then(|c| world.club(c)).map(|c| c.short_name.clone()).unwrap_or_else(|| "Free agent".into());
        career.duties.done.insert(format!("bid-{id}-{year}"));
        let (title, detail) = if fee == 0 {
            (
                format!("Approach {} ({from})", p.person.full_name()),
                format!("{} is on your shortlist and available without a transfer fee; we would open contract talks.", p.person.full_name()),
            )
        } else {
            (
                format!("Bid {} for {} ({from})", market::money(fee), p.person.full_name()),
                format!(
                    "{} is on your shortlist. {from} value him at about {}; we would open at {}.",
                    p.person.full_name(),
                    market::money(t.price),
                    market::money(fee)
                ),
            )
        };
        let mut job = Job::new(Duty::TransferBids, title, detail, Action::Bid { player_id: id, fee }).cost(fee);
        if fee > 0 && over > fee && t.clause.is_none() {
            job = job.slip(
                Action::Bid { player_id: id, fee: over },
                format!("bid {} for {}, well over what {from} would have taken.", market::money(over), p.person.full_name()),
                over - fee,
            );
        }
        super::act_job(world, career, job);
        made += 1;
    }
    if !left.is_empty() {
        let h = holder(career, Duty::TransferBids);
        let who = holder_name(world, career, h);
        const SHOWN: usize = 8;
        let more = left.len().saturating_sub(SHOWN);
        log(career, Duty::TransferBids, &who, format!("Left {} shortlisted players alone for now.", left.len()));
        if super::mode(career, Duty::TransferBids) != super::Mode::Quiet {
            left.truncate(SHOWN);
            let tail = if more > 0 { format!("\n\nAnd {more} more for much the same reasons.") } else { String::new() };
            career.message(&who, "Shortlist: no bid for now", format!("I have looked at the shortlist and left these players alone:\n{}{tail}", left.join("\n")));
        }
    }
}

pub(crate) fn bid(world: &mut World, career: &mut Career, player: Id, fee: i64) -> Result<String, String> {
    let id = market::make_offer(world, career, player, false, Offer::fee(fee))?;
    career.duties.talks.insert(id, String::new());
    Ok(format!("The bid is in. {}", word(world, career, id)))
}

/// Where a deal stands, for the staff member's report.
fn word(world: &World, career: &Career, deal: u32) -> String {
    let Some(d) = career.market.deals.iter().find(|d| d.id == deal) else { return String::new() };
    match d.stage {
        Stage::PersonalTerms => format!("{} accepted. His contract is next.", d.from.and_then(|c| world.club(c)).map(|c| c.short_name.as_str()).unwrap_or("They")),
        Stage::Done => format!("{} has signed.", d.player_name),
        _ => d.note.clone(),
    }
}

/// The next step in talks staff opened.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Step {
    /// A better offer to the selling club.
    Raise { fee: i64 },
    /// Pay what the selling club wants.
    Accept,
    /// The player's contract, up to the wage his side asks.
    Contract { package: Box<crate::talk::negotiate::Package>, max_wage: i64 },
    /// Walk away.
    End,
}

impl Step {
    /// Whether the talks are still where this step belongs.
    pub(crate) fn fits(&self, d: &market::Deal) -> bool {
        match self {
            Step::Raise { fee } => d.stage == Stage::ClubTalks && *fee > d.offer.fee,
            Step::Accept => d.stage == Stage::ClubTalks && d.counter.is_some(),
            Step::Contract { .. } => d.stage == Stage::PersonalTerms,
            Step::End => matches!(d.stage, Stage::ClubTalks | Stage::PersonalTerms),
        }
    }
}

pub(crate) fn answer(world: &mut World, career: &mut Career, deal: u32, step: &Step) -> Result<String, String> {
    let player = career.market.deals.iter().find(|d| d.id == deal && step.fits(d)).map(|d| d.player_id).ok_or("the talks have moved on")?;
    match step {
        Step::Raise { fee } => market::revise_offer(world, career, deal, Offer::fee(*fee))?,
        Step::Accept => market::accept_counter(world, career, deal)?,
        Step::Contract { package, max_wage } => {
            crate::talk::negotiate::staff_sign(world, career, player, (**package).clone(), *max_wage)?;
        }
        Step::End => {
            market::withdraw(career, deal)?;
            return Ok("We have pulled out.".into());
        }
    }
    Ok(word(world, career, deal))
}

/// Sees the talks staff opened through: a step a day, or as many as it
/// takes on the last day of the window.
fn talks(world: &mut World, career: &mut Career) {
    let club = career.club_id;
    let deals = &career.market.deals;
    career.duties.talks.retain(|id, _| deals.iter().any(|d| d.id == *id && d.to == club && d.open()));
    let last = market::window_closes_now(career) == Some(career.date);
    for id in career.duties.talks.keys().copied().collect::<Vec<_>>() {
        for _ in 0..if last { 8 } else { 1 } {
            if !next_step(world, career, id, last) {
                break;
            }
        }
    }
}

/// Takes the next step in one deal. False when there is nothing to do.
fn next_step(world: &mut World, career: &mut Career, id: u32, last: bool) -> bool {
    let Some(d) = career.market.deals.iter().find(|d| d.id == id).cloned() else { return false };
    let point = |d: &market::Deal| format!("{:?}-{}", d.stage, d.rounds);
    // Each point in the talks is answered once. If you turned the answer
    // down, or hold the contract talks yourself, the deal is yours.
    if !matches!(d.stage, Stage::ClubTalks | Stage::PersonalTerms)
        || (d.updated >= career.date && !last)
        || career.duties.talks.get(&id) == Some(&point(&d))
        || career.talk.negotiations.iter().any(|n| n.player == d.player_id && n.live())
    {
        return false;
    }
    let Some(p) = world.player(d.player_id).cloned() else { return false };
    let name = &d.player_name;
    let from = d.from.and_then(|c| world.club(c)).map(|c| c.short_name.clone()).unwrap_or_default();
    let end = |why: String| (format!("End the talks for {name}"), why, Step::End, 0);
    let (title, detail, step, cost) = if p.club_id != d.from {
        end(format!("{name} has moved elsewhere."))
    } else if d.stage == Stage::ClubTalks {
        let Some(counter) = d.counter.as_ref().map(|c| c.fee) else { return false };
        let clause = market::binding_fee(world, career, &p, career.club_id).filter(|c| *c < counter);
        let ask = clause.unwrap_or(counter);
        let ceiling = market::staff_ceiling(world, career, &p, Some(id));
        let real = d.offer.fee + market::raise_step(world, career, &p);
        // Meet them half way while they still listen, then settle.
        let half = market::round_fee((d.offer.fee + ask) as f64 / 2.0);
        let raise = |fee: i64| {
            (
                format!("Raise the bid for {name} to {}", market::money(fee)),
                format!("{from} turned down {} and want {}.", market::money(d.offer.fee), market::money(counter)),
                Step::Raise { fee },
                fee,
            )
        };
        if d.rounds < 3 && half >= real && half <= ceiling && half < ask {
            raise(half)
        } else if ask <= ceiling {
            match clause {
                Some(c) => raise(c),
                None => (
                    format!("Pay {} for {name}", market::money(ask)),
                    format!("{from} will not go lower, and he is worth it to us."),
                    Step::Accept,
                    ask,
                ),
            }
        } else if d.rounds < 4 && ceiling >= real {
            raise(ceiling)
        } else {
            end(format!("{from} want {}, and I would not go above {}.", market::money(ask), market::money(ceiling)))
        }
    } else {
        // A good negotiator talks the wage down a little.
        let skill = super::competence(world, career, Duty::TransferBids, holder(career, Duty::TransferBids)).unwrap_or(50);
        match crate::talk::negotiate::signing_ask(world, career, id, 1.0 - (f64::from(skill) - 50.0) / 500.0) {
            Ok((package, max_wage)) => {
                let upfront = package.signing_bonus.max(0).saturating_add(package.agent_fee.max(0));
                (
                    format!("Agree a contract with {name}: {} year{} at {}/wk", package.years, if package.years == 1 { "" } else { "s" }, market::money(package.wage_weekly)),
                    format!("The fee is agreed. We would offer {}, and go up to {}/wk.", package.summary(), market::money(max_wage)),
                    Step::Contract { package: Box::new(package), max_wage },
                    upfront,
                )
            }
            Err(why) => end(why),
        }
    };
    career.duties.talks.insert(id, point(&d));
    super::act_job(world, career, Job::new(Duty::TransferBids, title, detail, Action::Talks { deal_id: id, step }).cost(cost));
    // It did not go through (the wage budget, a full squad) and nobody is
    // being asked: do not leave the other side waiting.
    let stuck = career.market.deals.iter().any(|x| x.id == id && x.open() && point(x) == point(&d));
    let asked = career.duties.proposals.iter().any(|x| matches!(&x.action, Action::Talks { deal_id, .. } if *deal_id == id));
    if stuck && !asked {
        let job = Job::new(Duty::TransferBids, format!("End the talks for {name}"), "We cannot get this one done.", Action::Talks { deal_id: id, step: Step::End });
        super::act_job(world, career, job);
        return false;
    }
    !asked
}

fn surplus(world: &mut World, career: &mut Career) {
    let club = career.club_id;
    let min_age = profile::opt(career, Duty::SellSurplus, "min_age") as u32;
    let bold = profile::risk(career, Duty::SellSurplus) == profile::Risk::Bold;
    let today = career.date;
    let picks: Vec<(Id, String, u32, Role)> = world
        .squad(club)
        .filter(|p| p.squad == SquadRole::Senior && p.loan.is_none() && !career.market.listed.contains(&p.id))
        .filter(|p| p.person.birth_date.age_on(today) >= min_age)
        .map(|p| (p.id, p.person.full_name(), p.person.birth_date.age_on(today), market::role_at(world, club, p)))
        .filter(|(_, _, _, r)| matches!(r, Role::Backup) || (bold && matches!(r, Role::Prospect)))
        .take(3)
        .collect();
    // A mistake lists a regular by error.
    let regular = world
        .squad(club)
        .find(|p| matches!(market::role_at(world, club, p), Role::Regular) && !career.market.listed.contains(&p.id))
        .map(|p| (p.id, p.person.full_name()));
    for (id, name, age, _) in picks {
        if career.duties.done.contains(&format!("list-{id}-{}", career.season.year)) {
            continue;
        }
        career.duties.done.insert(format!("list-{id}-{}", career.season.year));
        let mut job = Job::new(
            Duty::SellSurplus,
            format!("Put {name} up for sale"),
            format!("{name} ({age}) is not in our plans and his wage could go elsewhere. Bids will come to whoever answers them."),
            Action::List { player_id: id },
        );
        if let Some((rid, rname)) = &regular {
            job = job.slip(Action::List { player_id: *rid }, format!("put {rname}, a regular, up for sale by mistake."), 0);
        }
        super::act_job(world, career, job);
    }
}

pub(crate) fn list(world: &World, career: &mut Career, player: Id) -> Result<String, String> {
    let loan = career.market.loan_listed.contains(&player);
    market::set_listing(world, career, player, true, loan)?;
    let name = world.player(player).map(|p| p.person.full_name()).unwrap_or_default();
    Ok(format!("{name} is on the transfer list."))
}

/// Effective playing-time share below which a loanee should be recalled.
/// Returns `None` when the user has explicitly set the threshold to 0%.
pub fn effective_recall_threshold(world: &World, career: &Career, player: &Player, loan_club: Id) -> Option<f64> {
    let raw = profile::opt(career, Duty::LoanListing, "recall_below");
    if raw == 0 {
        return None;
    }
    if raw > 0 {
        return Some(raw as f64 / 100.0);
    }
    let age = player.person.birth_date.age_on(career.date);
    let pot_gap = player.hidden.potential.saturating_sub(player.ability);
    let base = if age <= 20 && pot_gap >= 8 {
        0.38
    } else if (age <= 22 && pot_gap >= 4) || age <= 20 {
        0.30
    } else if age <= 22 {
        0.24
    } else {
        0.18
    };
    let parent_tier = world.club(career.club_id).map(|c| crate::worldgen::tier_index(c.tier)).unwrap_or(0) as i32;
    let loan_tier = world.club(loan_club).map(|c| crate::worldgen::tier_index(c.tier)).unwrap_or(parent_tier as usize) as i32;
    let tier_diff = loan_tier - parent_tier;
    let tier_adj = if tier_diff > 0 {
        (0.06 * f64::from(tier_diff)).min(0.12)
    } else {
        -0.05
    };
    let risk_adj = -0.05 * f64::from(profile::risk(career, Duty::LoanListing).sign());
    Some((base + tier_adj + risk_adj).clamp(0.12, 0.55))
}

/// Effective minimum wage share (%) a borrowing club must cover for a loanee.
/// When `Guardrails.loan_wage_pct` is `None` (Auto), adapts to player profile,
/// loan-listed status and club finances.
pub fn effective_loan_wage_pct(world: &World, career: &Career, player: Option<&Player>, loan_listed: bool, for_bid: bool) -> u8 {
    if let Some(custom) = career.duties.rules.loan_wage_pct {
        let clamped = custom.min(100);
        return if for_bid && !loan_listed { clamped.max(75) } else { clamped };
    }
    let wage_room = market::available_wage_room(world, career, career.club_id);
    let balance = world.club(career.club_id).map(|c| c.finances.balance).unwrap_or(0);
    let tight = wage_room <= 0 || balance < 0;
    let comfortable = wage_room > 50_000 && balance > 2_000_000;

    let raw: u8 = if !loan_listed {
        if tight {
            90
        } else if comfortable {
            75
        } else {
            80
        }
    } else if let Some(p) = player {
        let age = p.person.birth_date.age_on(career.date);
        let pot_gap = p.hidden.potential.saturating_sub(p.ability);
        let wage = p.contract.as_ref().map(|c| c.wage_weekly).unwrap_or(0);
        if age <= 21 && pot_gap >= 8 {
            if tight {
                45
            } else if comfortable && wage <= 25_000 {
                10
            } else {
                25
            }
        } else if age <= 22 {
            if tight {
                60
            } else if comfortable {
                30
            } else {
                45
            }
        } else if tight || wage >= 60_000 {
            85
        } else if comfortable {
            60
        } else {
            70
        }
    } else {
        50
    };
    (((u16::from(raw) + 2) / 5) * 5).min(100) as u8
}

fn loan_watch(world: &mut World, career: &mut Career) {
    let club = career.club_id;
    let out: Vec<(Id, String, Id)> = extra::loans::out_on_loan(world, club).filter_map(|p| p.club_id.map(|c| (p.id, p.person.full_name(), c))).collect();
    for (id, name, at) in out {
        let Some(player) = world.player(id) else { continue };
        if player.loan.as_ref().is_some_and(|l| l.clauses.mandatory_buy.is_some()) {
            continue;
        }
        let Some(line) = effective_recall_threshold(world, career, player, at) else { continue };
        let (apps, games) = extra::loans::spell_stats(career, player);
        if games < 6 {
            continue;
        }
        let share = apps as f64 / games as f64;
        if share >= line || career.duties.done.contains(&format!("recall-{id}-{}", career.season.year)) {
            continue;
        }
        career.duties.done.insert(format!("recall-{id}-{}", career.season.year));
        let club_name = world.club(at).map(|c| c.short_name.clone()).unwrap_or_default();
        let target_pct = (line * 100.0).round() as u32;
        let actual_pct = (share * 100.0).round() as u32;
        let job = Job::new(
            Duty::LoanListing,
            format!("Recall {name} from {club_name}"),
            format!(
                "{name} has played {apps} of {club_name}'s {games} games ({actual_pct}%, below our {target_pct}% target). He is not getting the football the loan was for."
            ),
            Action::Recall { player_id: id },
        );
        super::act_job(world, career, job);
    }
}

fn registration(world: &mut World, career: &mut Career) {
    let who = holder_name(world, career, holder(career, Duty::Registration));
    let season = career.season.year;
    // Homegrown places lost.
    let c = extra::registration::count(world, career);
    if c.lost > 0 && !career.duties.done.contains(&format!("hg-{season}")) {
        career.duties.done.insert(format!("hg-{season}"));
        career.message(
            &who,
            "Homegrown places",
            format!(
                "We have {} homegrown players registered, so {} places in the squad are lost. Signing or promoting homegrown players would win them back.",
                c.homegrown, c.lost
            ),
        );
        log(career, Duty::Registration, &who, format!("Warned you that {} squad places are lost for want of homegrown players.", c.lost));
    }
    // Work permits for shortlisted players.
    let club = career.club_id;
    for id in career.market.shortlist.clone() {
        let Some(p) = world.player(id) else { continue };
        if let extra::registration::Permit::Refused(why) = extra::registration::permit(world, career, club, p) {
            let key = format!("permit-{id}-{season}");
            if career.duties.done.insert(key) {
                let name = p.person.full_name();
                career.message(
                    &who,
                    &format!("Work permit: {name}"),
                    format!("{name} would not get a work permit ({why}). You can appeal once a season on the Registration screen before making an offer."),
                );
                log(career, Duty::Registration, &who, format!("Warned you that {name} would need a work permit appeal."));
            }
        }
    }
    // A better player left out while a weaker one holds a place (or an open slot exists).
    if !extra::registration::open(career) {
        return;
    }
    let out: Vec<&Player> = world
        .squad(club)
        .filter(|p| career.extra.registration.left_out.contains(&p.id) && extra::registration::needs_place_for_season(p, season))
        .collect();
    let Some(best_out) = out.iter().max_by_key(|p| (p.ability, p.id)) else { return };
    let (bid, bname) = (best_out.id, best_out.person.full_name());
    if extra::registration::can_register_without_drop(world, career, bid) {
        let job = Job::new(
            Duty::Registration,
            format!("Register {bname}"),
            format!("{bname} is left out of the registered squad even though there is room to register him."),
            Action::SwapRegistration { register: bid, drop: None },
        );
        super::act_job(world, career, job);
        return;
    }
    let reg_gks = world
        .squad(club)
        .filter(|p| p.position == Position::GK && extra::registration::needs_place_for_season(p, season) && extra::registration::eligible(career, p.id))
        .count();
    let weakest_in = world
        .squad(club)
        .filter(|p| extra::registration::needs_place_for_season(p, season) && extra::registration::eligible(career, p.id))
        .filter(|p| !(p.position == Position::GK && reg_gks <= 1 && best_out.position != Position::GK))
        .filter(|p| extra::registration::can_swap(world, career, bid, p.id))
        .min_by_key(|p| (p.ability, p.id));
    let Some(w) = weakest_in else { return };
    if best_out.ability <= w.ability + 3 {
        return;
    }
    let (wid, wname) = (w.id, w.person.full_name());
    let job = Job::new(
        Duty::Registration,
        format!("Register {bname} in place of {wname}"),
        format!("{bname} is left out of the registered squad while {wname}, a weaker player, holds a place."),
        Action::SwapRegistration { register: bid, drop: Some(wid) },
    );
    super::act_job(world, career, job);
}

/// Default clauses when staff accept a bid: a sell-on share, a buy-back for
/// young players, and loan terms. Returns a line for the log.
pub(crate) fn clauses(world: &World, career: &mut Career, deal_id: u32) -> Option<String> {
    let r = career.duties.rules;
    let today = career.date;
    let (is_binding, loan_min_pct) = {
        let d = career.market.deals.iter().find(|d| d.id == deal_id)?;
        let binding = d.kind == market::DealKind::Permanent
            && d.offer.installments <= 1
            && world.player(d.player_id).and_then(|p| market::binding_fee(world, career, p, d.to)).is_some_and(|b| d.offer.fee >= b);
        let min_pct = (d.kind == market::DealKind::Loan).then(|| {
            let loan_listed = career.market.loan_listed.contains(&d.player_id);
            effective_loan_wage_pct(world, career, world.player(d.player_id), loan_listed, false)
        });
        (binding, min_pct)
    };
    if is_binding {
        return None;
    }
    let d = career.market.deals.iter_mut().find(|d| d.id == deal_id)?;
    let mut said = Vec::new();
    match d.kind {
        market::DealKind::Loan => {
            let min_pct = loan_min_pct.unwrap_or(50);
            if d.offer.loan_wage_pct < min_pct {
                d.offer.loan_wage_pct = min_pct;
                said.push(format!("they pay {min_pct}% of his wage"));
            }
            if !r.loan_option && d.offer.option_to_buy.is_some() {
                d.offer.option_to_buy = None;
                said.push("no option to buy".to_string());
            }
        }
        _ => {
            if r.sell_on_pct > d.offer.sell_on_pct {
                d.offer.sell_on_pct = r.sell_on_pct.min(50);
                said.push(format!("a {}% sell-on clause", d.offer.sell_on_pct));
            }
            let young = world.player(d.player_id).is_some_and(|p| p.person.birth_date.age_on(today) <= u32::from(r.buy_back_age));
            if young && r.buy_back_age > 0 && d.offer.fee > 0 {
                let price = market::round_fee(d.offer.fee as f64 * f64::from(r.buy_back_pct) / 100.0);
                if price > 0 && d.offer.buy_back_fee.is_none_or(|cur| price < cur) {
                    // Store on the deal offer so `market::complete()` atomically records the
                    // buy-back into `career.duties.buy_backs` upon completion (and nothing is
                    // leaked if terms or medical later collapse).
                    d.offer.buy_back_fee = Some(price);
                    said.push(format!("a buy-back at {}", market::money(price)));
                }
            }
        }
    }
    (!said.is_empty()).then(|| format!("Our terms: {}.", said.join(", ")))
}

/// Brings a player back under a buy-back clause: the fee is set, so only
/// his contract is left to agree.
pub fn buy_back(world: &mut World, career: &mut Career, player: Id) -> Result<String, String> {
    let b = career.duties.buy_backs.iter().find(|b| b.player_id == player).cloned().ok_or("there is no buy-back clause for him")?;
    if career.date > b.until {
        return Err("the buy-back clause has expired".into());
    }
    let p = world.player(player).ok_or("unknown player")?;
    if p.club_id != Some(b.club_id) {
        return Err("he has moved on, so the clause has lapsed".into());
    }
    if p.loan.is_some() {
        return Err("he is out on loan and cannot move until the loan ends".into());
    }
    let id = market::make_offer(world, career, player, false, Offer::fee(b.price))?;
    let d = career.market.deals.iter().find(|d| d.id == id).cloned().ok_or("unknown deal")?;
    if d.kind != market::DealKind::Permanent || d.stage != market::Stage::PersonalTerms {
        market::collapse(career, id, "Buy-back clause could not be triggered.".into());
        return Err(if d.kind == market::DealKind::PreContract {
            "He is in the last months of his contract — approach him on a pre-contract instead, or wait for the transfer window.".into()
        } else if d.note.is_empty() {
            "the buy-back clause could not be triggered".into()
        } else {
            d.note
        });
    }
    Ok(format!("The buy-back clause is triggered: {} for {}. Now agree his contract on the Transfers screen.", market::money(b.price), b.name))
}
