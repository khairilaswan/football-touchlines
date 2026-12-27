//! The network: what the club knows of each nation and region, the budget,
//! data packs, the scouting philosophy, partner clubs and the schools.

use serde::{Deserialize, Serialize};

use crate::model::{Id, Player, World};

use super::tune::{area, club, money};
use super::{home_nation, tier, Career, Partner};

/// How the club likes to find players. It shapes what scouts bring back.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Philosophy {
    /// A bit of everything.
    #[default]
    Balanced,
    /// Data first: scouts cover more players, each a little less deeply.
    Data,
    /// Eye test first: fewer players, seen properly, more trips in person.
    Eye,
    /// Youth first: young players with room to grow.
    Youth,
    /// Bargains: good value, ending contracts and free agents.
    Bargain,
}

impl Philosophy {
    pub const ALL: [Philosophy; 5] = [Philosophy::Balanced, Philosophy::Data, Philosophy::Eye, Philosophy::Youth, Philosophy::Bargain];

    pub fn label(self) -> &'static str {
        match self {
            Philosophy::Balanced => "Balanced",
            Philosophy::Data => "Data first",
            Philosophy::Eye => "Eye test first",
            Philosophy::Youth => "Youth first",
            Philosophy::Bargain => "Bargain hunting",
        }
    }

    pub fn blurb(self) -> &'static str {
        match self {
            Philosophy::Balanced => "Scouts cover the brief with no particular slant.",
            Philosophy::Data => "Scouts watch more players each week, a little less deeply. Analyst numbers count for more in meetings.",
            Philosophy::Eye => "Scouts watch fewer players but see them properly. Reports are more confident.",
            Philosophy::Youth => "Scouts lean towards players of 21 and under, and meetings put potential first.",
            Philosophy::Bargain => "Scouts look harder at ending contracts, free agents and cheap players. Meetings put value for money first.",
        }
    }

    /// (players watched per week, knowledge gain) multipliers.
    pub fn work(self) -> (f64, f64) {
        match self {
            Philosophy::Data => (1.5, 0.75),
            Philosophy::Eye => (0.7, 1.35),
            _ => (1.0, 1.0),
        }
    }
}

fn region_key(nation: &str, region: &str) -> String {
    format!("{nation}/{region}")
}

/// Sets up the network the first time, and the budget each season.
pub fn ensure(world: &World, career: &mut Career) {
    crate::career::extra::clubhouse::seed_affiliates_from_heritage(world, career);
    if career.scouting.areas.is_empty() {
        let home = home_nation(world, career);
        let region = world.club(career.club_id).map(|c| c.region.clone()).unwrap_or_default();
        let mut start: Vec<(String, f32)> = vec![(home.clone(), area::HOME_NATION())];
        if !region.is_empty() {
            start.push((region_key(&home, &region), area::HOME_REGION()));
        }
        // Nations the club's scouts come from start a little known.
        for s in world.club_staff(career.club_id).filter(|s| super::people::is_scout(s)) {
            let n = s.person.nationality.clone();
            if n != home && !start.iter().any(|(k, _)| *k == n) {
                start.push((n, area::HOME_NATION() * 0.4));
            }
        }
        for (k, v) in start {
            career.scouting.areas.insert(k.clone(), v);
            career.scouting.area_start.insert(k, v);
        }
    }
    let year = career.season.year;
    if career.scouting.budget.year != year {
        let total = money::BUDGET()[tier(world, career)];
        career.scouting.budget = super::Budget { year, total, spent: 0, lines: Default::default() };
        career.scouting.packs.retain(|(_, y)| *y == year);
    }
    if career.scouting.delegate {
        super::super::duties::ensure(world, career);
    }
}

/// Spends scouting money: out of the club's balance, against the budget.
pub fn spend(world: &mut World, career: &mut Career, line: &str, amount: i64) {
    flush_spend(world, career);
    if amount <= 0 {
        return;
    }
    let club = career.club_id;
    if let Some(c) = world.clubs.iter_mut().find(|c| c.id == club) {
        c.finances.balance -= amount;
    }
    if let Some(cs) = career.clubs.get_mut(&club) {
        cs.ledger.scouting += amount;
    }
    let b = &mut career.scouting.budget;
    b.spent += amount;
    *b.lines.entry(line.to_string()).or_insert(0) += amount;
}

/// Charges the season scouting budget immediately from `&World` paths and
/// queues the matching club-balance/ledger debit for [`flush_spend`].
pub fn spend_deferred(career: &mut Career, line: &str, amount: i64) {
    if amount <= 0 {
        return;
    }
    let b = &mut career.scouting.budget;
    b.spent += amount;
    *b.lines.entry(line.to_string()).or_insert(0) += amount;
    career.scouting.unsettled_spend += amount;
}

/// Settles any deferred scouting spend against the club's cash balance and ledger.
pub fn flush_spend(world: &mut World, career: &mut Career) {
    let amount = career.scouting.unsettled_spend;
    if amount <= 0 {
        return;
    }
    career.scouting.unsettled_spend = 0;
    let club = career.club_id;
    if let Some(c) = world.clubs.iter_mut().find(|c| c.id == club) {
        c.finances.balance -= amount;
    }
    if let Some(cs) = career.clubs.get_mut(&club) {
        cs.ledger.scouting += amount;
    }
}

/// Money left this season.
pub fn left(career: &Career) -> i64 {
    career.scouting.budget.total - career.scouting.budget.spent
}

/// Checks a one-off cost fits the budget.
pub fn afford(career: &Career, amount: i64, what: &str) -> Result<(), String> {
    if amount > left(career) {
        return Err(format!(
            "{what} costs {}, but only {} of the scouting budget is left this season.",
            super::market::money(amount),
            super::market::money(left(career).max(0))
        ));
    }
    Ok(())
}

/// Whether scouts can still afford to work abroad.
pub fn abroad_allowed(career: &Career) -> bool {
    let b = &career.scouting.budget;
    b.total <= 0 || (b.spent as f64) < b.total as f64 * money::ABROAD_STOP()
}

/// A scout's work in a nation (and the player's region) this week.
pub fn learn_area(world: &World, career: &mut Career, scout: Id, nation: &str, p: &Player) {
    if nation.is_empty() {
        return;
    }
    let gain = area::WEEKLY_GAIN() / 3.0;
    bump(career, nation, gain);
    if let Some(c) = p.club_id.and_then(|c| world.club(c)) {
        bump(career, &region_key(&c.nation, &c.region), area::REGION_GAIN() / 3.0);
    }
    let m = career.scouting.scout_areas.entry(scout).or_default();
    let v = m.entry(nation.to_string()).or_insert(0.0);
    *v = (*v + area::SCOUT_GAIN() / 3.0).min(60.0);
}

pub(crate) fn bump(career: &mut Career, key: &str, gain: f32) {
    let v = career.scouting.areas.entry(key.to_string()).or_insert(0.0);
    *v = (*v + gain).min(100.0);
    career.scouting.area_start.entry(key.to_string()).or_insert(0.0);
}

/// Weekly: areas nobody worked in fade a little; partners, affiliates, and sister clubs keep theirs up.
pub fn weekly(world: &World, career: &mut Career, worked: &[String]) {
    let mut partners: Vec<String> = career.scouting.partners.iter().filter_map(|p| world.club(p.club)).map(|c| c.nation.clone()).collect();
    for a in &career.extra.clubhouse.affiliates {
        if a.clauses.shared_scouting {
            if let Some(c) = world.club(a.club) {
                if !partners.contains(&c.nation) {
                    partners.push(c.nation.clone());
                }
            }
        }
    }
    for sid in crate::career::extra::clubhouse::sister_clubs_of(world, career.club_id) {
        if let Some(c) = world.club(sid) {
            if !partners.contains(&c.nation) {
                partners.push(c.nation.clone());
            }
        }
    }
    for n in &partners {
        bump(career, n, area::PARTNER_GAIN());
    }
    let keys: Vec<String> = career.scouting.areas.keys().cloned().collect();
    for k in keys {
        let nation = k.split('/').next().unwrap_or("").to_string();
        if worked.iter().any(|w| *w == k || *w == nation) || partners.contains(&nation) {
            continue;
        }
        let floor = career.scouting.area_start.get(&k).copied().unwrap_or(0.0) * area::FLOOR_SHARE();
        if let Some(v) = career.scouting.areas.get_mut(&k) {
            *v = (*v - area::DECAY()).max(floor);
        }
    }
}

// ------------------------------------------------------------- data packs

/// Data packs are free for the club's own league.
pub fn has_pack(world: &World, career: &Career, competition: Id) -> bool {
    world.club(career.club_id).is_some_and(|c| c.competition_id == competition)
        || career.scouting.packs.iter().any(|(c, y)| *c == competition && *y == career.season.year)
}

pub fn pack_price(world: &World, career: &Career) -> i64 {
    money::DATA_PACK()[tier(world, career)]
}

pub fn buy_pack(world: &mut World, career: &mut Career, competition: Id) -> Result<String, String> {
    super::can_act(career)?;
    let comp = world.competition(competition).ok_or("unknown competition")?;
    if comp.kind != crate::model::CompetitionKind::League {
        return Err("Data packs cover leagues only.".into());
    }
    let name = comp.name.clone();
    if has_pack(world, career, competition) {
        return Err(format!("You already have the {name} data."));
    }
    let price = pack_price(world, career);
    afford(career, price, "That data pack")?;
    spend(world, career, "Data packs", price);
    let year = career.season.year;
    career.scouting.packs.push((competition, year));
    Ok(format!("Bought the {name} data pack for {}. Analyst numbers for every player there are now in the reports.", super::market::money(price)))
}

// ------------------------------------------------------------ philosophy

pub fn set_philosophy(career: &mut Career, p: Philosophy) -> Result<(), String> {
    super::can_act(career)?;
    career.scouting.philosophy = p;
    Ok(())
}

pub fn set_delegate(world: &World, career: &mut Career, on: bool) -> Result<(), String> {
    super::can_act(career)?;
    super::super::duties::set_scouting_delegate(world, career, on)
}

// --------------------------------------------------------------- partners

pub fn partner_price(world: &World, career: &Career) -> i64 {
    money::PARTNER()[tier(world, career)]
}

pub(super) fn credit_partner(world: &mut World, career: &mut Career, club_id: Id, amount: i64) {
    if amount <= 0 {
        return;
    }
    if let Some(c) = world.clubs.iter_mut().find(|c| c.id == club_id) {
        c.finances.balance += amount;
    }
    if let Some(cs) = career.clubs.get_mut(&club_id) {
        cs.ledger.commercial += amount;
    }
}

pub fn add_partner(world: &mut World, career: &mut Career, club_id: Id) -> Result<String, String> {
    super::can_act(career)?;
    if crate::career::extra::clubhouse::takeover_freeze(career).is_some() {
        return Err("Club partnerships are frozen while takeover talks are underway.".into());
    }
    if club_id == career.club_id {
        return Err("That is your own club.".into());
    }
    let c = world.club(club_id).ok_or("unknown club")?;
    let name = c.name.clone();
    let mine = world.club(career.club_id).ok_or("no club")?;
    if world.is_reserve_club(career.club_id) || world.is_reserve_club(club_id) {
        return Err("Reserve and B-teams cannot enter club partnerships.".into());
    }
    if crate::career::extra::clubhouse::is_rival(world, career.club_id, club_id) {
        return Err(format!("{name} are rivals: neither board would agree to a partnership."));
    }
    if c.reputation > mine.reputation {
        return Err(format!("{name} are bigger than us: they would want to be the senior partner."));
    }
    if career.scouting.partners.iter().any(|p| p.club == club_id) {
        return Err(format!("{name} are already a partner."));
    }
    if career.scouting.partners.len() >= club::MAX_PARTNERS() {
        return Err(format!("The club already has {} partner clubs. End one first.", club::MAX_PARTNERS()));
    }
    let price = partner_price(world, career);
    afford(career, price, "A partnership")?;
    spend(world, career, "Partner clubs", price);
    credit_partner(world, career, club_id, price);
    let year = career.season.year;
    career.scouting.partners.push(Partner { club: club_id, since: career.date, paid: year });
    crate::career::extra::clubhouse::sync_heritage_link(
        world,
        career.club_id,
        club_id,
        crate::model::AffiliationKind::Partner,
        career.date.year,
        "Scouting knowledge and first look at young players",
    );
    let nation = world.club(club_id).map(|c| c.nation.clone()).unwrap_or_default();
    bump(career, &nation, 10.0);
    Ok(format!(
        "{name} are now a partner club ({} this season). We learn more about {} every week, and they put their best youngsters our way first.",
        super::market::money(price),
        world.nation_name(&nation)
    ))
}

pub fn drop_partner(career: &mut Career, club_id: Id) -> Result<(), String> {
    super::can_act(career)?;
    let before = career.scouting.partners.len();
    career.scouting.partners.retain(|p| p.club != club_id);
    if before == career.scouting.partners.len() {
        return Err("not a partner club".into());
    }
    Ok(())
}

pub fn drop_partner_world(world: &mut World, career: &mut Career, club_id: Id) -> Result<(), String> {
    drop_partner(career, club_id)?;
    crate::career::extra::clubhouse::remove_heritage_link(world, career.club_id, club_id, crate::model::AffiliationKind::Partner);
    Ok(())
}

/// Clubs that could become partners: smaller clubs, abroad or lower down.
pub fn partner_candidates(world: &World, career: &Career) -> Vec<(Id, String, String, u8)> {
    let Some(mine) = world.club(career.club_id) else { return vec![] };
    if world.is_reserve_club(mine.id) {
        return vec![];
    }
    let mut v: Vec<(Id, String, String, u8, u8)> = world
        .clubs
        .iter()
        .filter(|c| {
            c.id != mine.id
                && c.reputation <= mine.reputation
                && (c.nation != mine.nation || c.tier > mine.tier)
                && !world.is_reserve_club(c.id)
                && !crate::career::extra::clubhouse::is_rival(world, mine.id, c.id)
        })
        .filter(|c| !career.scouting.partners.iter().any(|p| p.club == c.id))
        .map(|c| (c.id, c.name.clone(), world.nation_name(&c.nation), c.tier, c.reputation))
        .collect();
    v.sort_by(|a, b| b.4.cmp(&a.4).then(a.0.cmp(&b.0)));
    v.into_iter().take(40).map(|(i, n, nn, t, _)| (i, n, nn, t)).collect()
}

// ----------------------------------------------------------------- schools

pub fn school_price(world: &World, career: &Career, level: u8) -> i64 {
    money::SCHOOLS()[tier(world, career)] * i64::from(level)
}

pub fn set_schools(career: &mut Career, level: u8) -> Result<(), String> {
    super::can_act(career)?;
    if level > club::SCHOOL_LEVELS() {
        return Err(format!("The schools network goes up to level {}.", club::SCHOOL_LEVELS()));
    }
    career.scouting.schools.level = level;
    Ok(())
}

/// Extra youngsters and potential the schools network gives the intake,
/// prorated by months actually funded this season so toggling the level on
/// intake day grants no free bonus.
pub fn school_bonus(career: &Career) -> (i64, i32) {
    let s = &career.scouting.schools;
    let funded = if s.paid_year == career.season.year { f64::from(s.season_points) / 6.0 } else { 0.0 };
    let l = f64::from(s.level).min(funded);
    let ready = s.finds.iter().filter(|f| f.joined.is_none() && f.ready_for <= super::super::academy::intake_year(career)).count() as i64;
    let extra = ((l * club::SCHOOL_INTAKE()).floor() as i64).max(ready).min(4);
    (extra, (l * club::SCHOOL_POTENTIAL()).round() as i32)
}
