//! The club's business beyond the weekly books: where the season's money
//! is heading, moving money between the budgets, stadium naming rights,
//! affiliated clubs, the club's vision, the supporters and takeovers.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::career::pages::{self, act, ccell, cell, fact, facts, meter, money_input, note, pcell, row, select, tab, table, toned, Block, Page};
use crate::career::{market, news, Career, FixtureKind};
use crate::date::Date;
use crate::model::{Id, Loan, OwnerKind, Player, SquadRole, World};
use crate::rng::{hash_str, Rng};

crate::knobs! {
    KNOBS in "clubhouse", group "finance", section "Budget swaps";
    /// A pound a week on the wage budget is worth this much transfer budget.
    pub WAGE_TO_TRANSFER: i64 = 50;
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Naming {
    pub sponsor: String,
    pub old_name: String,
    pub yearly: i64,
    pub until: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Affiliate {
    pub club: Id,
    pub since: Date,
    pub yearly: i64,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Aim {
    /// Minutes for players the club trained itself.
    Youth,
    /// Sign players aged 24 or under.
    SignYoung,
    /// Score more than most of the division.
    Attack,
    /// Keep wages inside the budget.
    Wages,
    /// Finish above the board's expected position.
    Climb,
    /// Keep the ball: more possession than the opponent on average.
    Possession,
    /// Concede fewer goals than most of the division.
    Defence,
    /// Sell for more than the club spends on fees.
    DevelopSell,
    /// Most league minutes for players from the club's own country.
    Homegrown,
}

impl Aim {
    pub const ALL: [Aim; 9] =
        [Aim::Attack, Aim::Possession, Aim::Defence, Aim::Youth, Aim::SignYoung, Aim::Homegrown, Aim::DevelopSell, Aim::Wages, Aim::Climb];
    pub fn key(self) -> &'static str {
        match self {
            Aim::Youth => "youth",
            Aim::SignYoung => "sign_young",
            Aim::Attack => "attack",
            Aim::Wages => "wages",
            Aim::Climb => "climb",
            Aim::Possession => "possession",
            Aim::Defence => "defence",
            Aim::DevelopSell => "develop_sell",
            Aim::Homegrown => "homegrown",
        }
    }
    pub fn from_key(k: &str) -> Option<Aim> {
        Aim::ALL.into_iter().find(|a| a.key() == k)
    }
    /// Playing style, squad building or money.
    pub fn kind(self) -> &'static str {
        match self {
            Aim::Attack | Aim::Possession | Aim::Defence => "Style of play",
            Aim::Youth | Aim::SignYoung | Aim::Homegrown => "Squad building",
            Aim::DevelopSell | Aim::Wages => "Money",
            Aim::Climb => "Results",
        }
    }
}

impl Aim {
    pub fn title(self) -> &'static str {
        match self {
            Aim::Possession => "Keep the ball: possession football",
            Aim::Defence => "Be hard to beat",
            Aim::DevelopSell => "Develop players and sell at a profit",
            Aim::Homegrown => "Build around players from our own country",
            Aim::Youth => "Give minutes to players the club trained",
            Aim::SignYoung => "Sign players aged 24 or under",
            Aim::Attack => "Play attacking football",
            Aim::Wages => "Keep the wage bill inside the budget",
            Aim::Climb => "Finish above where the squad is expected to",
        }
    }
    pub fn how(self) -> &'static str {
        match self {
            Aim::Possession => "The team averages more than 52% of the ball in its matches this season.",
            Aim::Defence => "The team is in the top half of the division for fewest goals conceded.",
            Aim::DevelopSell => "Transfer fees received this season are at least what the club pays out.",
            Aim::Homegrown => "At least half of all league minutes go to players from the club's own country.",
            Aim::Youth => "At least a tenth of all league minutes go to club-trained players.",
            Aim::SignYoung => "The average age of the season's signings is 24 or under.",
            Aim::Attack => "The team is in the top half of the division for goals scored.",
            Aim::Wages => "Weekly wages are at or under the wage budget when the season ends.",
            Aim::Climb => "The final league position beats the board's expectation.",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Bid {
    pub name: String,
    pub kind: OwnerKind,
    pub announced: Date,
    pub completes: Date,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct ClubHouse {
    #[serde(default)]
    pub naming: Option<Naming>,
    #[serde(default)]
    pub affiliates: Vec<Affiliate>,
    #[serde(default)]
    pub affiliate_asked: Option<Date>,
    #[serde(default)]
    pub vision: Vec<Aim>,
    #[serde(default)]
    pub vision_club: Id,
    /// Past seasons: year, aim, met.
    #[serde(default)]
    pub vision_past: Vec<(i32, Aim, bool)>,
    #[serde(default)]
    pub takeover: Option<Bid>,
    #[serde(default)]
    pub takeovers: Vec<(Date, String)>,
}

const SPONSORS: [&str; 8] =
    ["Northlight Energy", "Calder and Wren", "Harbourline", "Brightwater Foods", "Kestrel Air", "Oakfield Motors", "Tallow Bank", "Redmere Telecom"];

fn tier_of(world: &World, club: Id) -> usize {
    crate::worldgen::tier_index(world.club(club).map(|c| c.tier).unwrap_or(5))
}

// ------------------------------------------------------------ projection

struct Projection {
    weeks_done: i64,
    weeks_left: i64,
    rows: Vec<(&'static str, i64, i64)>,
    balance: i64,
    end_balance: i64,
}

fn projection(world: &World, career: &Career) -> Projection {
    let club = career.club_id;
    let l = career.clubs.get(&club).map(|c| c.ledger.clone()).unwrap_or_default();
    let start = Date::new(career.season.year, 7, 1);
    let weeks_done = (start.days_until(career.date) / 7).max(1);
    let weeks_left = (career.date.days_until(career.season.rollover) / 7).max(0);
    // Home games still to come scale the gate; the rest runs week by week.
    let home_played = career.season.fixtures.iter().filter(|f| f.home == club && f.result.is_some() && f.kind != FixtureKind::Friendly).count() as i64;
    let home_left = career.season.fixtures.iter().filter(|f| f.home == club && f.result.is_none() && f.kind != FixtureKind::Friendly).count() as i64;
    let weekly = |v: i64| v + v * weeks_left / weeks_done;
    let gate = if home_played > 0 { l.gate + l.gate / home_played * home_left } else { l.gate };
    let rows = vec![
        ("Gate", l.gate, gate),
        ("Television", l.tv, weekly(l.tv)),
        ("Commercial", l.commercial, weekly(l.commercial)),
        ("Sponsorship", l.sponsorship, weekly(l.sponsorship)),
        ("Prize money", l.prize, l.prize),
        ("Owner funding", l.owner_funding, l.owner_funding),
        ("Transfers in", l.transfers_in, l.transfers_in),
        ("Player fines", l.fines, l.fines),
        ("Player wages", -l.player_wages, -weekly(l.player_wages)),
        ("Staff wages", -l.staff_wages, -weekly(l.staff_wages)),
        ("Transfers out", -l.transfers_out, -l.transfers_out),
        ("Fees and bonuses", -l.fees_and_bonuses, -weekly(l.fees_and_bonuses)),
        ("Academy", -l.academy, -weekly(l.academy)),
        ("Scouting", -l.scouting, -weekly(l.scouting)),
        ("Facilities", -l.facilities, -weekly(l.facilities)),
        ("Loan repayments", -l.loans, -weekly(l.loans)),
        ("Tax", -l.tax, -l.tax),
    ];
    let balance = world.club(club).map(|c| c.finances.balance).unwrap_or(0);
    let so_far: i64 = rows.iter().map(|r| r.1).sum();
    let full: i64 = rows.iter().map(|r| r.2).sum();
    Projection { weeks_done, weeks_left, rows, balance, end_balance: balance + (full - so_far) }
}

// ------------------------------------------------------------ budgets

pub fn shift_budget(world: &mut World, career: &mut Career, to_wages: bool, amount: i64) -> Result<String, String> {
    if !(career.seat.trades() || career.seat.owner) || career.sacked {
        return Err("Whoever runs the club's transfers moves money between the budgets.".into());
    }
    if amount <= 0 {
        return Err("Enter an amount to move.".into());
    }
    let wages = market::weekly_wages(world, career.club_id);
    let c = world.clubs.iter_mut().find(|c| c.id == career.club_id).ok_or("No club.")?;
    if to_wages {
        // `amount` of transfer budget becomes weekly wage budget.
        if amount > c.finances.transfer_budget {
            return Err("That is more than the transfer budget.".into());
        }
        let weekly = amount / WAGE_TO_TRANSFER();
        if weekly <= 0 {
            return Err(format!("Move at least {}.", market::money(WAGE_TO_TRANSFER())));
        }
        c.finances.transfer_budget -= weekly * WAGE_TO_TRANSFER();
        c.finances.wage_budget_weekly += weekly;
        Ok(format!("{} of transfer budget is now {} a week of wage budget.", market::money(weekly * WAGE_TO_TRANSFER()), market::money(weekly)))
    } else {
        // `amount` a week of spare wage budget becomes transfer budget.
        let spare = c.finances.wage_budget_weekly - wages.0 - wages.1;
        if amount > spare {
            return Err(format!("Only {} a week of the wage budget is unspent.", market::money(spare.max(0))));
        }
        c.finances.wage_budget_weekly -= amount;
        c.finances.transfer_budget += amount * WAGE_TO_TRANSFER();
        Ok(format!("{} a week of wage budget is now {} of transfer budget.", market::money(amount), market::money(amount * WAGE_TO_TRANSFER())))
    }
}

// ------------------------------------------------------------ naming rights

fn naming_offer(world: &World, career: &Career) -> (String, i64) {
    let club = career.club_id;
    let t = tier_of(world, club);
    let cap = world.club(club).and_then(|c| world.stadium(c.stadium_id)).map(|s| i64::from(s.capacity)).unwrap_or(5_000);
    let per_seat = [45, 18, 8, 4, 2][t];
    let rep = i64::from(world.club(club).map(|c| c.reputation).unwrap_or(40));
    let yearly = market::round_fee((cap * per_seat * (50 + rep) / 100) as f64);
    let k = (hash_str(&format!("naming-{club}-{}", career.season.year)) % SPONSORS.len() as u64) as usize;
    (SPONSORS[k].to_string(), yearly)
}

pub fn sell_naming(world: &mut World, career: &mut Career, years: i64) -> Result<String, String> {
    if !career.seat.owner && !career.seat.director || career.sacked {
        return Err("The owner or the director of football signs commercial deals of this size.".into());
    }
    if career.extra.clubhouse.naming.is_some() {
        return Err("The stadium's name is already sold.".into());
    }
    let years = years.clamp(3, 10) as i32;
    let (sponsor, yearly) = naming_offer(world, career);
    let club = career.club_id;
    let sid = world.club(club).map(|c| c.stadium_id).ok_or("No club.")?;
    let old = world.stadiums.iter().find(|s| s.id == sid).map(|s| s.name.clone()).ok_or("The club has no stadium.")?;
    let new_name = format!("{sponsor} Stadium");
    if let Some(s) = world.stadiums.iter_mut().find(|s| s.id == sid) {
        s.name = new_name.clone();
    }
    // The first year is paid on signing.
    if let Some(c) = world.clubs.iter_mut().find(|c| c.id == club) {
        c.finances.balance += yearly;
        // Traditional supporters do not like it.
        let f = &mut c.record.supporters.culture;
        f.sentiment = (i32::from(f.sentiment) - 15 - i32::from(f.hardcore_pct) / 4).clamp(-100, 100) as i8;
    }
    if let Some(cs) = career.clubs.get_mut(&club) {
        cs.ledger.sponsorship += yearly;
    }
    career.extra.clubhouse.naming = Some(Naming { sponsor: sponsor.clone(), old_name: old.clone(), yearly, until: career.season.year + years });
    crate::career::supporters::remember(
        career,
        club,
        crate::career::supporters::TerraceKind::NamingRights,
        format!("Sold naming rights of {old} to {sponsor}"),
        -6,
        8,
        None,
    );
    news::club_story(
        world,
        career,
        news::Category::Club,
        &format!("{old} renamed the {new_name}"),
        &format!("The club has sold the naming rights to its ground to {sponsor} for {years} years. Not every supporter is pleased."),
        55,
    );
    Ok(format!("{old} is now the {new_name}: {} a year for {years} years. The supporters are not all pleased.", market::money(yearly)))
}

// ------------------------------------------------------------ affiliates

fn affiliate_fee(world: &World, club: Id) -> i64 {
    [60_000, 25_000, 10_000, 5_000, 2_000][tier_of(world, club)]
}

fn suitable(world: &World, career: &Career, other: Id) -> bool {
    let (Some(me), Some(c)) = (world.club(career.club_id), world.club(other)) else { return false };
    c.nation == me.nation && c.tier > me.tier && c.tier <= me.tier + 3 && !career.extra.clubhouse.affiliates.iter().any(|a| a.club == c.id)
}

/// The best few in each of the divisions below.
fn affiliate_options(world: &World, career: &Career) -> Vec<Id> {
    let mut v: Vec<(u8, std::cmp::Reverse<u8>, Id)> =
        world.clubs.iter().filter(|c| suitable(world, career, c.id)).map(|c| (c.tier, std::cmp::Reverse(c.reputation), c.id)).collect();
    v.sort();
    let mut out = Vec::new();
    let mut per: std::collections::BTreeMap<u8, usize> = Default::default();
    for (tier, _, id) in v {
        let n = per.entry(tier).or_default();
        if *n < 5 {
            *n += 1;
            out.push(id);
        }
    }
    out
}

pub fn link(world: &mut World, career: &mut Career, other: Id) -> Result<String, String> {
    if !career.seat.at_club() || career.sacked {
        return Err("Only someone at the club can propose this.".into());
    }
    let today = career.date;
    if career.extra.clubhouse.affiliates.len() >= 2 {
        return Err("The club already has two affiliated clubs.".into());
    }
    if !suitable(world, career, other) {
        return Err("That club is not a suitable affiliate: it must be from this country, in a lower division.".into());
    }
    if !career.seat.owner {
        if career.extra.clubhouse.affiliate_asked.is_some_and(|d| d.days_until(today) < 90) {
            return Err("The board has dealt with this recently. Ask again in a few months.".into());
        }
        career.extra.clubhouse.affiliate_asked = Some(today);
        // The board weighs the cost against how it sees the manager.
        let conf = career.clubs.get(&career.club_id).map(|c| c.board_confidence).unwrap_or(50.0);
        if conf < 40.0 {
            return Err("The board has turned the idea down: it wants to see results before spending on a partner club.".into());
        }
    }
    let yearly = affiliate_fee(world, other);
    let club = career.club_id;
    let c = world.clubs.iter_mut().find(|c| c.id == club).ok_or("No club.")?;
    if c.finances.balance < yearly {
        return Err(format!("The club cannot afford the {} a year the link would cost.", market::money(yearly)));
    }
    c.finances.balance -= yearly;
    if let Some(o) = world.clubs.iter_mut().find(|c| c.id == other) {
        o.finances.balance += yearly;
    }
    if let Some(cs) = career.clubs.get_mut(&club) {
        cs.ledger.fees_and_bonuses += yearly;
    }
    career.extra.clubhouse.affiliates.push(Affiliate { club: other, since: today, yearly });
    let name = world.club(other).map(|c| c.name.clone()).unwrap_or_default();
    news::club_story(
        world,
        career,
        news::Category::Club,
        &format!("Link agreed with {name}"),
        &format!("The club has agreed a partnership with {name}, who will take young players on loan."),
        40,
    );
    Ok(format!("{name} are now an affiliated club for {} a year. You can send young players there on loan at once, without talks.", market::money(yearly)))
}

pub fn unlink(career: &mut Career, other: Id) -> Result<String, String> {
    if !career.seat.at_club() || career.sacked {
        return Err("Only someone at the club can end this.".into());
    }
    career.extra.clubhouse.affiliates.retain(|a| a.club != other);
    Ok("The link has been ended. Players on loan there stay until their loans finish.".into())
}

/// Sends a young player to an affiliated club until the season ends.
pub fn send(world: &mut World, career: &mut Career, player: Id, to: Id) -> Result<String, String> {
    if !career.seat.trades() || career.sacked {
        return Err("Whoever runs the club's transfers sends players on loan.".into());
    }
    if !career.extra.clubhouse.affiliates.iter().any(|a| a.club == to) {
        return Err("That is not an affiliated club.".into());
    }
    let club = career.club_id;
    let until = Date::new(career.season.year + 1, 6, 30);
    let today = career.date;
    let age = world.player(player).map(|p| world.age(&p.person)).unwrap_or(99);
    if market::window_closes(today).is_none() {
        return Err(format!("Loans need the transfer window open; it opens on {}.", market::next_window_opens(today)));
    }
    if world.squad(to).filter(|p| p.squad == SquadRole::Senior).count() >= market::MAX_SENIORS() {
        return Err("Their squad is full.".into());
    }
    {
        let p = world.players.iter().find(|p| p.id == player && p.club_id == Some(club) && p.loan.is_none()).ok_or("He is not yours to loan.")?;
        super::registration::loan_check(world, p, club, to)?;
    }
    let p = world.players.iter_mut().find(|p| p.id == player && p.club_id == Some(club) && p.loan.is_none()).ok_or("He is not yours to loan.")?;
    if age > 23 {
        return Err("Affiliated clubs take players of 23 or under.".into());
    }
    let name = p.person.full_name();
    p.club_id = Some(to);
    p.squad = SquadRole::Senior;
    p.loan = Some(Loan { parent_id: club, until, wage_pct: 0, option_to_buy: None, clauses: Default::default() });
    super::loans::started(world, player, today);
    career.market.loan_listed.remove(&player);
    career.market.listed.remove(&player);
    let other = world.club(to).map(|c| c.name.clone()).unwrap_or_default();
    Ok(format!("{name} joins {other} on loan until {until}. The club keeps paying his wages."))
}

// ------------------------------------------------------------ vision

pub(super) fn pick_vision(world: &World, career: &Career) -> Vec<Aim> {
    let club = world.club(career.club_id);
    let owner = club.and_then(|c| world.owner(c.owner_id));
    let mut scored: Vec<(i32, Aim)> = vec![
        (i32::from(club.map(|c| c.record.youth_importance).unwrap_or(50)), Aim::Youth),
        (i32::from(owner.map(|o| o.long_term_vision).unwrap_or(50)), Aim::SignYoung),
        (i32::from(owner.map(|o| o.fan_relations).unwrap_or(50)), Aim::Attack),
        (i32::from(owner.map(|o| o.financial_prudence).unwrap_or(50)) + 5, Aim::Wages),
        (i32::from(owner.map(|o| o.personality.ambition).unwrap_or(50)), Aim::Climb),
        (i32::from(club.map(|c| c.reputation).unwrap_or(50)) - 8 + (hash_str(&format!("aim-poss-{}", career.club_id)) % 15) as i32, Aim::Possession),
        (45 + (hash_str(&format!("aim-def-{}", career.club_id)) % 20) as i32, Aim::Defence),
        (i32::from(owner.map(|o| o.financial_prudence).unwrap_or(50)) - 10 + (hash_str(&format!("aim-sell-{}", career.club_id)) % 15) as i32, Aim::DevelopSell),
        (40 + (hash_str(&format!("aim-home-{}", career.club_id)) % 25) as i32, Aim::Homegrown),
    ];
    scored.sort_by(|a, b| b.0.cmp(&a.0));
    scored.into_iter().take(3).map(|x| x.1).collect()
}

/// Where an aim stands now: met, and a line saying why.
pub(super) fn judge(world: &World, career: &Career, aim: Aim) -> (bool, String) {
    let club = career.club_id;
    let comp = world.club(club).map(|c| c.competition_id).unwrap_or(0);
    match aim {
        Aim::Youth => {
            let (mut own, mut all) = (0u64, 0u64);
            if let (Some(c), Some(stats)) = (world.club(club), career.season.stats.get(&comp)) {
                for (id, line) in stats.iter().filter(|(_, l)| l.club_id == club) {
                    all += u64::from(line.minutes);
                    if world.player(*id).is_some_and(|p| matches!(p.homegrown_at(c), crate::model::Homegrown::ClubTrained)) {
                        own += u64::from(line.minutes);
                    }
                }
            }
            let pct = if all > 0 { own * 100 / all } else { 0 };
            (pct >= 10, format!("{pct}% of league minutes so far"))
        }
        Aim::SignYoung => {
            let start = Date::new(career.season.year, 7, 1);
            let ages: Vec<u32> = career
                .market
                .history
                .iter()
                .filter(|n| n.to == Some(club) && n.date >= start)
                .filter_map(|n| world.player(n.player_id))
                .map(|p| world.age(&p.person))
                .collect();
            if ages.is_empty() {
                (true, "No signings this season".into())
            } else {
                let avg = ages.iter().sum::<u32>() as f32 / ages.len() as f32;
                (avg <= 24.5, format!("Average age of {} signings: {avg:.1}", ages.len()))
            }
        }
        Aim::Attack => {
            let t = career.table(comp);
            let mut goals: Vec<(u16, Id)> = t.iter().map(|r| (r.goals_for, r.club_id)).collect();
            goals.sort_by(|a, b| b.0.cmp(&a.0));
            let rank = goals.iter().position(|x| x.1 == club).map(|i| i + 1).unwrap_or(goals.len());
            (rank * 2 <= goals.len().max(1), format!("{} for goals scored in the division", crate::career::ordinal(rank as u8)))
        }
        Aim::Wages => {
            let w = market::weekly_wages(world, club);
            let b = world.club(club).map(|c| c.finances.wage_budget_weekly).unwrap_or(0);
            (w.0 + w.1 <= b, format!("{} a week against a budget of {}", market::money(w.0 + w.1), market::money(b)))
        }
        Aim::Possession => {
            let year = career.season.year;
            let v: Vec<f32> =
                career.statlab.matches.iter().filter(|m| m.season == year && m.club_id == club && m.possession > 0.0).map(|m| m.possession).collect();
            if v.is_empty() {
                (false, "No matches yet".into())
            } else {
                let avg = v.iter().sum::<f32>() / v.len() as f32;
                (avg > 52.0, format!("{avg:.0}% of the ball on average in {} match{}", v.len(), if v.len() == 1 { "" } else { "es" }))
            }
        }
        Aim::Defence => {
            let t = career.table(comp);
            let mut conceded: Vec<(u16, Id)> = t.iter().map(|r| (r.goals_against, r.club_id)).collect();
            conceded.sort_by(|a, b| a.0.cmp(&b.0));
            let rank = conceded.iter().position(|x| x.1 == club).map(|i| i + 1).unwrap_or(conceded.len());
            (rank * 2 <= conceded.len().max(1), format!("{} for fewest goals conceded in the division", crate::career::ordinal(rank as u8)))
        }
        Aim::DevelopSell => {
            let l = career.clubs.get(&club).map(|c| c.ledger.clone()).unwrap_or_default();
            (l.transfers_in >= l.transfers_out, format!("{} received, {} paid out", market::money(l.transfers_in), market::money(l.transfers_out)))
        }
        Aim::Homegrown => {
            let nation = world.club(club).map(|c| c.nation.clone()).unwrap_or_default();
            let (mut own, mut all) = (0u64, 0u64);
            if let Some(stats) = career.season.stats.get(&comp) {
                for (id, line) in stats.iter().filter(|(_, l)| l.club_id == club) {
                    all += u64::from(line.minutes);
                    if world.player(*id).is_some_and(|p| nation.is_empty() || p.person.nationality == nation) {
                        own += u64::from(line.minutes);
                    }
                }
            }
            let pct = if all > 0 { own * 100 / all } else { 0 };
            (all > 0 && pct >= 50, format!("{pct}% of league minutes so far"))
        }
        Aim::Climb => {
            let pos = career.table(comp).iter().position(|r| r.club_id == club).map(|i| i as u8 + 1).unwrap_or(0);
            let exp = career.clubs.get(&club).map(|c| c.expected_position).unwrap_or(0);
            (pos > 0 && pos < exp, format!("{} now, expected {}", crate::career::ordinal(pos), crate::career::ordinal(exp)))
        }
    }
}

// ------------------------------------------------------------ takeover

fn takeover_person(world: &World, rng: &mut Rng) -> Option<(crate::model::Person, crate::model::Appearance)> {
    // A name put together from two people in the game, so it fits the world.
    let pool: Vec<&crate::model::Staff> = world.staff.iter().filter(|s| world.age(&s.person) >= 45).collect();
    if pool.len() < 2 {
        return None;
    }
    let (a, b) = (rng.pick(&pool), rng.pick(&pool));
    let mut person = a.person.clone();
    person.last_name = b.person.last_name.clone();
    person.aliases.clear();
    person.identity = Default::default();
    Some((person, a.appearance.clone()))
}

fn complete_takeover(world: &mut World, career: &mut Career, bid: &Bid) {
    let club = career.club_id;
    let mut rng = Rng::new(career.seed ^ hash_str(&format!("takeover-{}", bid.announced)));
    let Some(old) = world.club(club).and_then(|c| world.owner(c.owner_id)).cloned() else { return };
    let Some((person, appearance)) = takeover_person(world, &mut rng) else { return };
    let id = world.owners.iter().map(|o| o.id).max().unwrap_or(0) + 1;
    let mut new = old.clone();
    new.id = id;
    new.person = person;
    new.appearance = appearance;
    new.kind = bid.kind;
    new.wealth = (old.wealth as f64 * rng.uniform(1.3, 3.0)) as i64;
    for v in [
        &mut new.involvement,
        &mut new.business_acumen,
        &mut new.willingness_to_invest,
        &mut new.interference,
        &mut new.risk_tolerance,
        &mut new.financial_prudence,
        &mut new.decision_making,
        &mut new.trust_in_management,
        &mut new.long_term_vision,
        &mut new.fan_relations,
        &mut new.negotiating,
    ] {
        *v = rng.range_u32(30, 85) as u8;
    }
    new.personality.ambition = rng.range_u32(50, 95) as u8;
    new.personality.patience = rng.range_u32(25, 80) as u8;
    let name = new.person.full_name();
    world.owners.push(new);
    let cname = world.club(club).map(|c| c.name.clone()).unwrap_or_default();
    if let Some(c) = world.clubs.iter_mut().find(|c| c.id == club) {
        c.owner_id = id;
    }
    // A new owner starts from a neutral view of the manager.
    if let Some(conf) = career.clubs.get(&club).map(|cs| cs.board_confidence) {
        crate::career::board::shift_confidence(career, club, (55.0 - conf) / 2.0, "A new owner took over");
    }
    career.extra.clubhouse.vision.clear();
    career.extra.clubhouse.takeovers.push((career.date, format!("{name} ({}) bought the club from {}", bid.name, old.person.full_name())));
    news::club_story(
        world,
        career,
        news::Category::Club,
        &format!("{cname} takeover complete"),
        &format!("{name}, of {}, is the new owner of {cname}.", bid.name),
        85,
    );
    career.message("Board", "New owner", format!("The takeover is complete. {name} is the club's new owner and will set out a new vision for the club. Your position is being looked at afresh: results in the coming weeks matter."));
}

const BIDDERS: [(&str, OwnerKind); 6] = [
    ("a local business group", OwnerKind::LocalBusiness),
    ("an overseas investment fund", OwnerKind::Investor),
    ("a consortium of former players", OwnerKind::Consortium),
    ("a supporters' trust", OwnerKind::FanTrust),
    ("a sports investment group", OwnerKind::Investor),
    ("a family-owned holding company", OwnerKind::Consortium),
];

// ------------------------------------------------------------ hooks

pub fn daily(world: &mut World, career: &mut Career) {
    if !career.seat.at_club() || career.sacked {
        return;
    }
    let today = career.date;
    let club = career.club_id;
    if career.extra.clubhouse.vision.is_empty() || career.extra.clubhouse.vision_club != club {
        career.extra.clubhouse.vision = pick_vision(world, career);
        career.extra.clubhouse.vision_club = club;
    }
    // Takeovers: never while the player owns the club.
    if career.seat.owner {
        career.extra.clubhouse.takeover = None;
        return;
    }
    if let Some(bid) = career.extra.clubhouse.takeover.clone() {
        if bid.completes <= today {
            career.extra.clubhouse.takeover = None;
            let mut rng = Rng::new(career.seed ^ hash_str(&format!("takeover-end-{}", bid.announced)));
            if rng.chance(0.65) {
                complete_takeover(world, career, &bid);
            } else {
                let cname = world.club(club).map(|c| c.name.clone()).unwrap_or_default();
                news::club_story(
                    world,
                    career,
                    news::Category::Club,
                    &format!("{cname} takeover collapses"),
                    &format!("Talks with {} have ended without a deal. The club stays in the same hands.", bid.name),
                    60,
                );
                career.message("Board", "Takeover talks over", format!("The talks with {} have ended without a deal. Nothing changes.", bid.name));
            }
        }
    } else if today.day == 1 {
        // Rare; a little likelier when the club is short of money.
        let balance = world.club(club).map(|c| c.finances.balance).unwrap_or(0);
        let mut rng = Rng::new(career.seed ^ hash_str(&format!("takeover-{today}")));
        if rng.chance(if balance < 0 { 0.03 } else { 0.012 }) {
            let (name, kind) = *rng.pick(&BIDDERS);
            let completes = today.add_days(i64::from(rng.range_u32(21, 50)));
            career.extra.clubhouse.takeover = Some(Bid { name: name.to_string(), kind, announced: today, completes });
            let cname = world.club(club).map(|c| c.name.clone()).unwrap_or_default();
            news::club_story(
                world,
                career,
                news::Category::Club,
                &format!("Takeover talks at {cname}"),
                &format!("{} is in talks to buy {cname}. A decision is expected within weeks.", capital(name)),
                75,
            );
            career.message(
                "Board",
                "Takeover talks",
                format!(
                    "You should hear this from us first: {name} is in talks to buy the club. We expect to know by {completes}. Until then, nothing changes."
                ),
            );
        }
    }
}

fn capital(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
        None => String::new(),
    }
}

/// The season's end: the vision is judged and the naming deal moves on a year.
pub fn season_end(world: &mut World, career: &mut Career) {
    if !career.seat.at_club() {
        return;
    }
    let club = career.club_id;
    let year = career.season.year;
    // Naming rights: next year's payment, or the name comes back.
    if let Some(n) = career.extra.clubhouse.naming.clone() {
        if year + 1 >= n.until {
            let sid = world.club(club).map(|c| c.stadium_id).unwrap_or(0);
            if let Some(s) = world.stadiums.iter_mut().find(|s| s.id == sid) {
                s.name = n.old_name.clone();
            }
            career.extra.clubhouse.naming = None;
            career.message(
                "Commercial director",
                "Naming rights ended",
                format!("The deal with {} has run out. The ground is {} again.", n.sponsor, n.old_name),
            );
        } else if let Some(c) = world.clubs.iter_mut().find(|c| c.id == club) {
            c.finances.balance += n.yearly;
        }
    }
    // Affiliates: the yearly fee, if the club can pay.
    let links = career.extra.clubhouse.affiliates.clone();
    for a in links {
        let can_pay = world.club(club).is_some_and(|c| c.finances.balance >= a.yearly);
        if !can_pay || world.club(a.club).is_none() {
            career.extra.clubhouse.affiliates.retain(|x| x.club != a.club);
            continue;
        }
        if let Some(c) = world.clubs.iter_mut().find(|c| c.id == club) {
            c.finances.balance -= a.yearly;
        }
        if let Some(c) = world.clubs.iter_mut().find(|c| c.id == a.club) {
            c.finances.balance += a.yearly;
        }
    }
}

/// The new club's business is its own.
pub fn reset(career: &mut Career) {
    let past = std::mem::take(&mut career.extra.clubhouse.takeovers);
    career.extra.clubhouse = ClubHouse { takeovers: past, ..Default::default() };
}

pub fn badge(career: &Career) -> usize {
    usize::from(career.extra.clubhouse.takeover.is_some())
}

pub fn page(world: &World, career: &Career) -> Page {
    let h = &career.extra.clubhouse;
    let club = career.club_id;
    let c = world.club(club);
    // Projection.
    let p = projection(world, career);
    let rows = p
        .rows
        .iter()
        .map(|(label, now, full)| {
            row(vec![
                cell(*label),
                cell(market::money(*now)).tone(if *now < 0 { "bad" } else { "" }),
                cell(market::money(*full)).tone(if *full < 0 { "bad" } else { "" }),
            ])
        })
        .collect();
    let money_tab = vec![
        facts(
            "Where the season is heading",
            vec![
                fact("In the bank now", market::money(p.balance)).tone(if p.balance < 0 { "bad" } else { "" }),
                fact("Expected at the season's end", market::money(p.end_balance))
                    .tone(if p.end_balance < 0 { "bad" } else { "good" })
                    .tip("Today's balance plus what the rest of the season should bring in and cost, at the rate so far."),
                fact("Weeks played and left", format!("{} and {}", p.weeks_done, p.weeks_left)),
            ],
        ),
        table("The season's books", &["", "So far", "Full season at this rate"], rows, ""),
        note(
            "Weekly lines run on at the rate so far. The gate follows the home games still to play. Transfers and prize money are counted only as they stand.",
        ),
    ];
    // Budgets.
    let fin = c.map(|c| c.finances.clone());
    let wages = market::weekly_wages(world, club);
    let spare = fin.as_ref().map(|f| f.wage_budget_weekly - wages.0 - wages.1).unwrap_or(0);
    let can_shift = (career.seat.trades() || career.seat.owner) && !career.sacked;
    let mut budget_tab = vec![
        facts(
            "Budgets",
            vec![
                fact("Transfer budget", market::money(fin.as_ref().map(|f| f.transfer_budget).unwrap_or(0))),
                fact("Wage budget", format!("{} a week", market::money(fin.as_ref().map(|f| f.wage_budget_weekly).unwrap_or(0)))),
                fact("Wages paid", format!("{} a week", market::money(wages.0 + wages.1))),
                fact("Wage budget unspent", format!("{} a week", market::money(spare))).tone(if spare < 0 { "bad" } else { "" }),
            ],
        ),
        note(format!(
            "Money can be moved between the two budgets: {} of transfer budget is worth {} a week of wages, and back again.",
            market::money(WAGE_TO_TRANSFER()),
            market::money(1)
        )),
    ];
    if can_shift {
        budget_tab.push(crate::career::pages::actions(
            "",
            vec![
                act("Move transfer budget into wages", "to_wages").input(money_input(
                    "amount",
                    "Transfer budget to give up",
                    (fin.as_ref().map(|f| f.transfer_budget).unwrap_or(0) / 4).max(0),
                )),
                act("Move wage budget into transfers", "to_transfers")
                    .input(money_input("amount", "Weekly wage budget to give up", spare.max(0) / 2))
                    .off((spare <= 0).then(|| "None of the wage budget is unspent.".to_string())),
            ],
        ));
    }
    // Season tickets: an estimate from the supporters' make-up.
    let culture = c.map(|c| c.record.supporters.culture.clone()).unwrap_or_default();
    let cap = c.and_then(|c| world.stadium(c.stadium_id)).map(|s| s.capacity).unwrap_or(0);
    let home: Vec<u32> = career
        .season
        .fixtures
        .iter()
        .filter(|f| f.home == club && f.kind == FixtureKind::League)
        .filter_map(|f| f.result.as_ref().map(|r| r.attendance))
        .collect();
    let avg = if home.is_empty() { c.map(|c| c.record.supporters.average_attendance).unwrap_or(0) } else { home.iter().sum::<u32>() / home.len() as u32 };
    let loyal = u32::from(culture.hardcore_pct) + u32::from(culture.core_pct) + u32::from(culture.family_pct) / 2;
    let holders = (avg * loyal.clamp(20, 80) / 100).min(cap);
    let price = career.clubs.get(&club).map(|x| x.ticket_price).unwrap_or_else(|| crate::career::economy::normal_ticket(world, club));
    budget_tab.push(facts(
        "The gate",
        vec![
            fact("Average home league crowd", avg.to_string()),
            fact("Season-ticket holders (estimate)", holders.to_string())
                .tip("Worked out from the share of committed supporters. Shown for information: gate income is still counted match by match."),
            fact("Match-by-match buyers", avg.saturating_sub(holders).to_string()),
            fact("Ticket price", market::money(price)),
            fact("Stadium capacity", cap.to_string()),
        ],
    ));
    // Naming rights.
    let mut naming_tab: Vec<Block> = Vec::new();
    match &h.naming {
        Some(n) => naming_tab.push(facts(
            "Naming rights",
            vec![
                fact("Sponsor", n.sponsor.clone()),
                fact("Paid each year", market::money(n.yearly)),
                fact("Runs until", format!("the end of the {}/{} season", n.until - 1, n.until % 100)),
                fact("The ground's own name", n.old_name.clone()),
            ],
        )),
        None => {
            let (sponsor, yearly) = naming_offer(world, career);
            naming_tab.push(note(format!("{sponsor} would pay {} a year to put its name on the ground. The money is paid each summer. Supporters, the most committed above all, will not like it.", market::money(yearly))));
            let who = career.seat.owner || career.seat.director;
            naming_tab.push(crate::career::pages::actions(
                "",
                vec![act("Sell the naming rights", "naming")
                    .input(select(
                        "years",
                        "For how long",
                        vec![("3".into(), "3 years".into()), ("5".into(), "5 years".into()), ("10".into(), "10 years".into())],
                        "5",
                    ))
                    .confirm("The stadium takes the sponsor's name for the length of the deal. Sell?")
                    .off((!who).then(|| "The owner or the director of football decides this.".to_string()))],
            ));
        }
    }
    // Affiliates.
    let mut aff_tab: Vec<Block> =
        vec![note("An affiliated club in a lower division takes your young players on loan at once, without talks, for a yearly fee. Up to two.")];
    let young: Vec<&Player> = {
        let mut v: Vec<&Player> = world.squad(club).filter(|p| p.loan.is_none() && world.age(&p.person) <= 23 && world.age(&p.person) >= 17).collect();
        v.sort_by(|a, b| b.hidden.potential.cmp(&a.hidden.potential).then(a.id.cmp(&b.id)));
        v.truncate(25);
        v
    };
    for a in &h.affiliates {
        let rows = young
            .iter()
            .map(|p| {
                let mut r = row(vec![pcell(world, p.id), cell(format!("{:?}", p.position)), cell(world.age(&p.person).to_string())]);
                if career.seat.trades() && !career.sacked {
                    r = r.act(
                        act("Send on loan", "send")
                            .arg("player", p.id)
                            .arg("to", a.club)
                            .confirm("He goes there until the end of the season; the club keeps paying him. Send him?"),
                    );
                }
                r
            })
            .collect();
        aff_tab.push(facts(
            &world.club(a.club).map(|c| c.name.clone()).unwrap_or_default(),
            vec![
                fact("Since", a.since.to_string()),
                fact("Costs each year", market::money(a.yearly)),
                fact("Their division", world.club(a.club).and_then(|c| world.competition(c.competition_id)).map(|k| k.name.clone()).unwrap_or_default()),
            ],
        ));
        aff_tab.push(table("Young players who could go", &["Player", "Pos", "Age"], rows, "No young players to send."));
        aff_tab.push(crate::career::pages::actions("", vec![act("End this link", "unlink").arg("club", a.club).danger().confirm("End the partnership?")]));
    }
    if h.affiliates.len() < 2 {
        let rows = affiliate_options(world, career)
            .into_iter()
            .map(|id| {
                row(vec![
                    ccell(world, id),
                    cell(world.club(id).and_then(|c| world.competition(c.competition_id)).map(|k| k.name.clone()).unwrap_or_default()),
                    cell(market::money(affiliate_fee(world, id))),
                ])
                .act(act("Propose a link", "link").arg("club", id).confirm(if career.seat.owner {
                    "Agree the partnership?"
                } else {
                    "Ask the board to agree this partnership?"
                }))
            })
            .collect();
        aff_tab.push(table("Clubs that could become affiliates", &["Club", "Division", "Yearly fee"], rows, "No suitable clubs."));
    }
    // Supporters.
    let exp = culture.expectation.map(|e| e.label().to_string()).unwrap_or_else(|| "Not known".into());
    let base = crate::career::economy::normal_ticket(world, club);
    let mut views = Vec::new();
    views.push(if culture.confidence >= 65 {
        ("Results", "Pleased with how the season is going.", "good")
    } else if culture.confidence >= 40 {
        ("Results", "Content, no more than that.", "")
    } else {
        ("Results", "Unhappy with results.", "bad")
    });
    views.push(if price > base * 13 / 10 {
        ("Ticket prices", "Think the club charges too much.", "bad")
    } else if price < base * 9 / 10 {
        ("Ticket prices", "Glad the club keeps prices down.", "good")
    } else {
        ("Ticket prices", "See the prices as fair.", "")
    });
    views.push(if h.naming.is_some() { ("The ground", "Still call it by its old name.", "bad") } else { ("The ground", "Proud of its name.", "") });
    if h.takeover.is_some() {
        views.push(("Ownership", "Nervous about the takeover talks.", "ok"));
    }
    let view_rows = views.into_iter().map(|(a, b, tone)| row(vec![cell(a), cell(b).tone(tone)])).collect();
    let groups = [
        ("Hardcore", culture.hardcore_pct),
        ("Core", culture.core_pct),
        ("Families", culture.family_pct),
        ("Fair-weather", culture.fair_weather_pct),
        ("Corporate", culture.corporate_pct),
        ("Casual", culture.casual_pct),
    ]
    .into_iter()
    .filter(|g| g.1 > 0)
    .map(|(n, v)| row(vec![cell(n), cell(format!("{v}%"))]))
    .collect();
    let credit = crate::career::supporters::credit_in_the_bank(career, club);
    let credit_label = if credit >= 15 {
        format!("Strong goodwill (+{credit})")
    } else if credit >= 5 {
        format!("Positive (+{credit})")
    } else if credit <= -15 {
        format!("Deep resentment ({credit})")
    } else if credit <= -5 {
        format!("Sceptical ({credit})")
    } else {
        "Neutral (0)".into()
    };
    let mem_rows: Vec<_> = crate::career::supporters::recall(career, club, 8)
        .into_iter()
        .map(|m| {
            let tone = if m.sentiment >= 4 {
                "good"
            } else if m.sentiment <= -4 {
                "bad"
            } else {
                ""
            };
            let tag = if m.importance >= 8 { "Club lore" } else { "Recent" };
            row(vec![cell(m.date.to_string()), cell(m.headline.clone()).tone(tone), cell(tag)])
        })
        .collect();
    let fans_tab = vec![
        meter("Supporter confidence", f32::from(culture.confidence), format!("{} of 100", culture.confidence)),
        facts(
            "The support",
            vec![
                fact("What they expect", exp),
                fact(
                    "Mood after recent results",
                    if culture.sentiment >= 25 {
                        "Buoyant"
                    } else if culture.sentiment <= -25 {
                        "Angry"
                    } else {
                        "Steady"
                    },
                )
                .tone(if culture.sentiment >= 25 {
                    "good"
                } else if culture.sentiment <= -25 {
                    "bad"
                } else {
                    ""
                }),
                fact("Credit in the bank", credit_label).tone(if credit >= 5 {
                    "good"
                } else if credit <= -5 {
                    "bad"
                } else {
                    ""
                }),
                fact("Fan base", c.map(|c| c.fan_base.to_string()).unwrap_or_default()),
            ],
        ),
        table("What they still remember", &["Date", "Memory", "Standing"], mem_rows, "No defining terrace memories yet."),
        table("What they think", &["About", "View"], view_rows, ""),
        table("Who they are", &["Group", "Share"], groups, "The make-up of the support is not recorded."),
    ];
    // Ownership.
    let mut own_tab: Vec<Block> = Vec::new();
    let owner = c.and_then(|c| world.owner(c.owner_id));
    if let Some(o) = owner {
        own_tab.push(facts(
            "The owner",
            vec![
                fact("Name", o.person.full_name()),
                fact("Kind", format!("{:?}", o.kind)),
                fact("Wealth", market::money(o.wealth)),
                fact("Ambition", o.personality.ambition.to_string()),
                fact("Patience", o.personality.patience.to_string()),
            ],
        ));
    }
    match &h.takeover {
        Some(b) => own_tab.push(toned(format!("Takeover talks: {} is in talks to buy the club. A decision is expected by {}.", b.name, b.completes), "ok")),
        None => own_tab.push(note(if career.seat.owner {
            "You own the club, so nobody can buy it from under you."
        } else {
            "Nobody is trying to buy the club. Takeovers are rare; a new owner brings a new vision and looks at the manager afresh."
        })),
    }
    let past = h.takeovers.iter().rev().map(|(d, t)| row(vec![cell(d.to_string()), cell(t.clone())])).collect();
    own_tab.push(table("Changes of owner", &["Date", "What happened"], past, "The club has not changed hands in your time."));
    Page {
        title: "Club business".into(),
        intro: "Where the money is heading, the budgets, naming rights, affiliated clubs, the supporters and who owns the club. The club's vision has its own screen.".into(),
        tabs: vec![
            tab("money", "Projection", money_tab),
            tab("budgets", "Budgets and gate", budget_tab),
            tab("fans", "Supporters", fans_tab),
            tab("affiliates", "Affiliates", aff_tab),
            tab("naming", "Naming rights", naming_tab),
            tab("owner", "Ownership", own_tab).badge(badge(career)),
        ],
        ..Default::default()
    }
}

pub fn run(world: &mut World, career: &mut Career, command: &str, args: &Value) -> Result<String, String> {
    match command {
        "to_wages" => shift_budget(world, career, true, pages::arg_i64(args, "amount")?),
        "to_transfers" => shift_budget(world, career, false, pages::arg_i64(args, "amount")?),
        "naming" => sell_naming(world, career, pages::arg_i64(args, "years")?),
        "link" => link(world, career, pages::arg_id(args, "club")?),
        "unlink" => unlink(career, pages::arg_id(args, "club")?),
        "send" => send(world, career, pages::arg_id(args, "player")?, pages::arg_id(args, "to")?),
        _ => Err("Unknown club command.".into()),
    }
}
