//! The director's side: the three-year squad plan with its gap warnings,
//! bids for shortlisted players, selling surplus players, loans (placing
//! and recalling), registration and default clauses with buy-backs.

use serde::{Deserialize, Serialize};

use crate::career::market::{self, Offer, Role};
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
    let window = market::window_closes(today).is_some();
    if today.day == 1 && delegated(career, Duty::SquadPlan) {
        plan_warnings(world, career);
    }
    if window && today.weekday() == 1 && delegated(career, Duty::TransferBids) {
        bids(world, career);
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
    let budget = world.club(career.club_id).map(|c| c.finances.transfer_budget.max(0)).unwrap_or(0);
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

fn bids(world: &mut World, career: &mut Career) {
    let club = career.club_id;
    let share = BID_SHARE()[profile::risk(career, Duty::TransferBids).index()];
    let targets: Vec<Id> = career.market.shortlist.clone();
    let mut made = 0;
    for id in targets {
        if made >= BIDS_A_WEEK() {
            break;
        }
        let Some(p) = world.player(id).cloned() else { continue };
        if p.club_id == Some(club) || p.club_id.is_none() || career.market.deals.iter().any(|d| d.open() && d.player_id == id && d.to == club) {
            continue;
        }
        if career.duties.done.contains(&format!("bid-{id}-{}", career.season.year)) {
            continue;
        }
        let asking = market::asking_price(world, career, &p);
        let fee = market::round_fee(asking as f64 * share);
        let over = market::round_fee(asking as f64 * share * OVERPAY());
        let from = p.club_id.and_then(|c| world.club(c)).map(|c| c.short_name.clone()).unwrap_or_default();
        career.duties.done.insert(format!("bid-{id}-{}", career.season.year));
        let job = Job::new(
            Duty::TransferBids,
            format!("Bid {} for {} ({from})", market::money(fee), p.person.full_name()),
            format!(
                "{} is on your shortlist. {from} value him at about {}; we would open at {}.",
                p.person.full_name(),
                market::money(asking),
                market::money(fee)
            ),
            Action::Bid { player_id: id, fee },
        )
        .cost(fee)
        .slip(
            Action::Bid { player_id: id, fee: over },
            format!("bid {} for {}, well over what {from} would have taken.", market::money(over), p.person.full_name()),
            over - fee,
        );
        super::act_job(world, career, job);
        made += 1;
    }
}

pub(crate) fn bid(world: &mut World, career: &mut Career, player: Id, fee: i64) -> Result<String, String> {
    let name = world.player(player).map(|p| p.person.full_name()).unwrap_or_default();
    market::make_offer(world, career, player, false, Offer::fee(fee))?;
    Ok(format!("A bid of {} for {name} is in; their answer will come to the Transfers screen.", market::money(fee)))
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
    let wage_room = market::wage_room(world, career.club_id);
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
        let Some(line) = effective_recall_threshold(world, career, player, at) else { continue };
        let games = career
            .season
            .fixtures
            .iter()
            .filter(|f| f.result.is_some() && f.kind != crate::career::calendar::FixtureKind::Friendly && (f.home == at || f.away == at))
            .count();
        if games < 6 {
            continue;
        }
        let apps = career.players.get(&id).map(|s| usize::from(s.apps)).unwrap_or(0);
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
    let loan_min_pct = career
        .market
        .deals
        .iter()
        .find(|d| d.id == deal_id && d.kind == market::DealKind::Loan)
        .map(|d| {
            let loan_listed = career.market.loan_listed.contains(&d.player_id);
            effective_loan_wage_pct(world, career, world.player(d.player_id), loan_listed, false)
        });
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
                let (player_id, name, club_id) = (d.player_id, d.player_name.clone(), d.to);
                career.duties.buy_backs.retain(|b| b.player_id != player_id);
                career.duties.buy_backs.push(BuyBack {
                    player_id,
                    name,
                    club_id,
                    price,
                    until: Date::new(today.year + BUY_BACK_YEARS(), today.month, today.day.min(28)),
                });
                said.push(format!("a buy-back at {}", market::money(price)));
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
