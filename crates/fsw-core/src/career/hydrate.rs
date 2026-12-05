//! A new career takes over the opening-day state a real-data world pack
//! records (see `model::history`): past seasons of players and staff, moves
//! already done or agreed, clauses and payments still running, injuries,
//! bans and club sanctions. A generated world has none of it, so this does
//! nothing there.
//!
//! The world keeps the sections as written; the career gets its own copy
//! in the places it already reads (player and staff history, the market,
//! the medical centre, player states and the financial rules).

use crate::date::Date;
use crate::model::*;

use super::extra::medical::{BodyPart, Injury, Treatment};
use super::market::{self, Deal, DealKind, Installment, News, Offer, Stage, Terms};
use super::{CompetitionSeason, Career, PastSeason, StaffSeason};

/// What [`hydrate_from_world`] took over, for the import notes and tests.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Hydrated {
    pub player_seasons: usize,
    pub staff_seasons: usize,
    pub past_moves: usize,
    pub agreed_moves: usize,
    pub clauses: usize,
    pub injuries: usize,
    pub bans: usize,
    pub sanctions: usize,
    /// Records that name a player or club not in the world.
    pub skipped: usize,
}

/// Copies the world's history and opening-day state into a new career.
/// Call once, when the career starts.
pub fn hydrate_from_world(world: &World, career: &mut Career) -> Hydrated {
    let mut h = Hydrated::default();
    if !world.has_history() {
        return h;
    }
    history(world, career, &mut h);
    moves(world, career, &mut h);
    clauses(world, career, &mut h);
    injuries(world, career, &mut h);
    bans(world, career, &mut h);
    sanctions(world, career, &mut h);
    h
}

fn club_name(world: &World, id: Option<Id>, name: &Option<String>) -> String {
    id.and_then(|c| world.club(c)).map(|c| c.name.clone()).or_else(|| name.clone()).unwrap_or_else(|| "an unknown club".into())
}

/// Past seasons, earliest first, ahead of any the career adds.
fn history(world: &World, career: &mut Career, h: &mut Hydrated) {
    for (&pid, seasons) in &world.player_history {
        if world.player(pid).is_none() {
            h.skipped += 1;
            continue;
        }
        let mut list: Vec<PastSeason> = seasons
            .iter()
            .map(|s| PastSeason {
                year: s.year,
                club_id: s.club_id.unwrap_or(0),
                club_name: if s.club_id.is_some_and(|c| world.club(c).is_some()) { None } else { s.club_name.clone() },
                loan: s.loan,
                apps: s.apps,
                goals: s.goals,
                assists: s.assists,
                average_rating: s.average_rating,
                by_competition: s
                    .competition_id
                    .map(|c| {
                        vec![CompetitionSeason {
                            competition_id: c,
                            apps: s.apps,
                            goals: s.goals,
                            assists: s.assists,
                            average_rating: s.average_rating,
                            ..Default::default()
                        }]
                    })
                    .unwrap_or_default(),
                ..Default::default()
            })
            .collect();
        list.sort_by_key(|s| s.year);
        h.player_seasons += list.len();
        let entry = career.player_history.entry(pid).or_default();
        list.append(entry);
        *entry = list;
    }
    for (&sid, seasons) in &world.staff_history {
        if world.staff.iter().all(|s| s.id != sid) {
            h.skipped += 1;
            continue;
        }
        // Only clubs in the world: a staff season names its club by id.
        let mut list: Vec<StaffSeason> =
            seasons.iter().filter_map(|s| s.club_id.filter(|c| world.club(*c).is_some()).map(|c| StaffSeason { year: s.year, club_id: c, role: s.role })).collect();
        list.sort_by_key(|s| s.year);
        h.staff_seasons += list.len();
        let entry = career.staff_history.entry(sid).or_default();
        list.append(entry);
        *entry = list;
    }
}

fn deal_kind(k: MoveKind) -> DealKind {
    match k {
        MoveKind::Permanent => DealKind::Permanent,
        MoveKind::Loan => DealKind::Loan,
        MoveKind::Free => DealKind::Free,
    }
}

/// Completed moves into the transfer history; agreed ones as deals that
/// complete on their date.
fn moves(world: &World, career: &mut Career, h: &mut Hydrated) {
    let mut past: Vec<&PastTransfer> = world.transfer_history.iter().collect();
    past.sort_by_key(|t| t.date);
    for t in past {
        let name = world.player(t.player_id).map(|p| p.person.full_name()).unwrap_or_default();
        if name.is_empty() {
            h.skipped += 1;
            continue;
        }
        let from = t.from_club_id.filter(|c| world.club(*c).is_some());
        let to = t.to_club_id.filter(|c| world.club(*c).is_some());
        let (from_name, to_name) = (club_name(world, t.from_club_id, &t.from_club_name), club_name(world, t.to_club_id, &t.to_club_name));
        let how = match t.kind {
            MoveKind::Loan => " on loan".to_string(),
            MoveKind::Free => " on a free transfer".to_string(),
            MoveKind::Permanent if t.fee > 0 => format!(" for {}", market::money(t.fee)),
            MoveKind::Permanent => String::new(),
        };
        career.market.history.push(News {
            date: t.date,
            player_id: t.player_id,
            player_name: name.clone(),
            from,
            to,
            kind: deal_kind(t.kind),
            fee: t.fee,
            text: format!("{name} joined {to_name} from {from_name}{how}."),
        });
        h.past_moves += 1;
    }
    for f in &world.future_transfers {
        let Some(p) = world.player(f.player_id) else {
            h.skipped += 1;
            continue;
        };
        if world.club(f.to_club_id).is_none() || p.club_id != Some(f.from_club_id) {
            h.skipped += 1;
            continue;
        }
        // A free move agreed in advance is a pre-contract.
        let kind = match f.kind {
            MoveKind::Free => DealKind::PreContract,
            k => deal_kind(k),
        };
        let mut offer = Offer::fee(f.fee);
        offer.installments = f.installments.clamp(1, 3);
        offer.sell_on_pct = f.sell_on_pct.min(50);
        offer.buy_back_fee = f.buy_back_fee;
        if kind == DealKind::Loan {
            offer.loan_until = Some(Date::new(f.completes.year + i32::from(f.completes.month >= 7), 6, 30));
            offer.loan_wage_pct = 100;
        }
        let terms = Terms {
            wage_weekly: f.wage_weekly,
            years: f.contract_years.max(1),
            signing_bonus: 0,
            release_clause: None,
            relegation_release: None,
            appearance_bonus: 0,
            goal_bonus: 0,
            role: f.role,
        };
        let id = career.market.next_deal_id;
        career.market.next_deal_id += 1;
        let to = world.club(f.to_club_id).map(|c| c.name.clone()).unwrap_or_default();
        career.market.deals.push(Deal {
            id,
            player_id: p.id,
            player_name: p.person.full_name(),
            from: Some(f.from_club_id),
            to: f.to_club_id,
            kind,
            offer,
            counter: None,
            demand: Some(terms.clone()),
            terms: Some(terms),
            agent_fee: 0,
            stage: Stage::Agreed,
            rounds: 0,
            terms_rounds: 0,
            created: f.agreed,
            updated: f.agreed,
            completes: Some(f.completes),
            note: format!("Agreed before the season: joins {to} on {}.", f.completes),
            ai_next: None,
            bonuses: None,
            stalls: 0,
            preagreed: true,
        });
        h.agreed_moves += 1;
    }
}

/// Sell-on shares, buy-back clauses and fees still being paid.
fn clauses(world: &World, career: &mut Career, h: &mut Hydrated) {
    let m = &mut career.market;
    let c = &world.active_clauses;
    for s in &c.sell_on {
        if world.player(s.player_id).is_none() || world.club(s.beneficiary_club_id).is_none() {
            h.skipped += 1;
            continue;
        }
        m.sell_on.insert(s.player_id, (s.beneficiary_club_id, s.pct.min(50)));
        h.clauses += 1;
    }
    for b in &c.buy_back {
        if world.player(b.player_id).is_none() || world.club(b.club_id).is_none() {
            h.skipped += 1;
            continue;
        }
        m.buy_back.insert(b.player_id, (b.club_id, b.fee));
        m.buy_back_until.insert(b.player_id, b.until);
        h.clauses += 1;
    }
    for i in &c.installments {
        if world.club(i.from_club_id).is_none() || world.club(i.to_club_id).is_none() {
            h.skipped += 1;
            continue;
        }
        m.installments.push(Installment {
            from: i.from_club_id,
            to: i.to_club_id,
            amount: i.amount,
            due: i.due,
            player_name: i.player_name.clone(),
            sell_on: None,
        });
        h.clauses += 1;
    }
}

fn body_part(s: &str) -> BodyPart {
    match s.to_ascii_lowercase().as_str() {
        "head" | "face" | "neck" => BodyPart::Head,
        "shoulder" | "arm" | "elbow" | "wrist" | "hand" | "collarbone" => BodyPart::Shoulder,
        "back" | "spine" => BodyPart::Back,
        "ribs" | "chest" => BodyPart::Ribs,
        "groin" | "adductor" => BodyPart::Groin,
        "hip" | "pelvis" => BodyPart::Hip,
        "thigh" | "quadriceps" | "quad" => BodyPart::Thigh,
        "hamstring" => BodyPart::Hamstring,
        "knee" | "acl" | "meniscus" => BodyPart::Knee,
        "calf" | "shin" | "achilles" => BodyPart::Calf,
        "ankle" => BodyPart::Ankle,
        "foot" | "toe" | "metatarsal" | "heel" => BodyPart::Foot,
        _ => BodyPart::General,
    }
}

/// Injuries carried into the start, with the pack's own names.
fn injuries(world: &World, career: &mut Career, h: &mut Hydrated) {
    for i in &world.starting_injuries {
        if world.player(i.player_id).is_none() || i.days_remaining == 0 {
            h.skipped += usize::from(world.player(i.player_id).is_none());
            continue;
        }
        let s = career.players.entry(i.player_id).or_default();
        s.injury_days = s.injury_days.max(i.days_remaining);
        let part = body_part(&i.part);
        let total = i.total_days.max(i.days_remaining);
        let since = i.since.unwrap_or_else(|| career.date.add_days(-i64::from(total - i.days_remaining)));
        let m = &mut career.extra.medical;
        m.parts.entry(i.player_id).or_default().push(part);
        m.open.insert(i.player_id, Injury { name: i.name.clone(), part, total_days: total, since, treatment: Treatment::Physio, recurrence: i.recurrence });
        h.injuries += 1;
    }
}

/// Suspensions carried into the start: one competition, the club's league
/// ("domestic"), or every competitive match.
fn bans(world: &World, career: &mut Career, h: &mut Hydrated) {
    for b in &world.starting_bans {
        let Some(p) = world.player(b.player_id) else {
            h.skipped += 1;
            continue;
        };
        if b.matches == 0 {
            continue;
        }
        let comp = match b.scope {
            BanScope::All => None,
            BanScope::Competition => match b.competition_id.filter(|c| world.competition(*c).is_some()) {
                Some(c) => Some(c),
                None => {
                    h.skipped += 1;
                    continue;
                }
            },
            BanScope::Domestic => match p.club_id.and_then(|c| world.club(c)).map(|c| c.competition_id) {
                Some(c) => Some(c),
                None => {
                    h.skipped += 1;
                    continue;
                }
            },
        };
        let s = career.players.entry(b.player_id).or_default();
        match comp {
            None => s.global_ban = s.global_ban.saturating_add(b.matches),
            Some(c) => {
                let n = s.competition_bans.entry(c).or_default();
                *n = n.saturating_add(b.matches);
            }
        }
        h.bans += 1;
    }
}

/// Points deductions and transfer embargoes clubs start under.
fn sanctions(world: &World, career: &mut Career, h: &mut Hydrated) {
    for s in &world.starting_sanctions {
        if world.club(s.club_id).is_none() {
            h.skipped += 1;
            continue;
        }
        let fp = &mut career.extra.fairplay;
        let points = s.points_deduction.unsigned_abs();
        if points > 0 {
            *fp.deductions.entry(s.club_id).or_default() += points;
        }
        if let Some(until) = s.transfer_embargo_until.filter(|d| *d >= career.date) {
            let e = fp.embargoes.entry(s.club_id).or_insert(until);
            *e = (*e).max(until);
            if s.club_id == career.club_id {
                fp.embargo_until = Some(fp.embargo_until.map_or(until, |d| d.max(until)));
            }
        }
        h.sanctions += 1;
    }
}
