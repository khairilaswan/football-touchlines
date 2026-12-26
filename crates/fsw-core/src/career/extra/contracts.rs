//! Contracts: every player's deal in one place (wage, length, bonuses,
//! release clauses, options and image rights), the talks under way, the
//! agents' fees and the image-rights payments.
//!
//! The negotiation itself is `talk::negotiate`; this module adds what a
//! signed contract costs month by month (image rights) and the overview.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::career::pages::{act, card, cards, cell, fact, facts, note, pcell, row, tab, table, Page, Row};
use crate::career::{market, Career};
use crate::date::Date;
use crate::model::{Id, Player, World};
use crate::talk::negotiate::{self, Status};

crate::knobs! {
    KNOBS in "contracts", group "transfers", section "Contracts and image rights";
    /// What the most famous player's image is worth a week to a top-division club (reputation 100).
    pub IMAGE_TOP: f64 = 60_000.0;
    /// Image value by the club's division, as a share of the top division's.
    pub IMAGE_TIER: [f64; 5] = [1.0, 0.3, 0.1, 0.04, 0.01] => labels ["Tier 1", "Tier 2", "Tier 3", "Tier 4", "Tier 5"];
    /// Players below this reputation have no image value worth paying for.
    pub IMAGE_FLOOR: u8 = 45;
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct AgentFee {
    pub date: Date,
    pub player: Id,
    pub amount: i64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Contracts {
    #[serde(default)]
    pub year: i32,
    /// Image-rights payments this season, by player.
    #[serde(default)]
    pub image_paid: BTreeMap<Id, i64>,
    /// Agents' fees paid on renewals (transfers pay theirs with the deal).
    #[serde(default)]
    pub agent_fees: Vec<AgentFee>,
}

/// What a player's image is worth a week, from his fame and the level his
/// club plays at.
pub fn image_weekly(world: &World, p: &Player) -> f64 {
    let rep = p.reputation.current.max(p.reputation.world).max(p.reputation.home);
    if rep < IMAGE_FLOOR() {
        return 0.0;
    }
    let tier = p.club_id.and_then(|c| world.club(c)).map(|c| c.tier).unwrap_or(3);
    let r = f64::from(rep) / 100.0;
    IMAGE_TOP() * r.powi(3) * IMAGE_TIER()[crate::worldgen::tier_index(tier)]
}

fn fresh(career: &mut Career) {
    let y = career.season.year;
    if career.extra.contracts.year != y {
        career.extra.contracts.year = y;
        career.extra.contracts.image_paid.clear();
        career.extra.contracts.agent_fees.retain(|f| f.date.days_until(Date::new(y, 7, 1)) < 365 * 2);
    }
}

pub fn note_agent_fee(career: &mut Career, player: Id, amount: i64) {
    fresh(career);
    let date = career.date;
    career.extra.contracts.agent_fees.push(AgentFee { date, player, amount });
}

/// First of the month: every club pays each player his share of his image
/// rights (the career club's payments are kept for its contracts page).
pub fn monthly(world: &mut World, career: &mut Career) {
    fresh(career);
    let mut by_club: BTreeMap<Id, i64> = BTreeMap::new();
    let mut mine: Vec<(Id, i64)> = Vec::new();
    for p in &world.players {
        let Some(club) = holder(p) else { continue };
        let pct = p.contract.as_ref().map(|c| c.terms.clauses.image_rights_pct).unwrap_or(0);
        if pct == 0 {
            continue;
        }
        let v = (image_weekly(world, p) * 52.0 / 12.0 * f64::from(pct) / 100.0).round() as i64;
        if v <= 0 {
            continue;
        }
        *by_club.entry(club).or_insert(0) += v;
        if club == career.club_id {
            mine.push((p.id, v));
        }
    }
    for (club, total) in by_club {
        crate::career::credit(world, career, club, -total, |l, v| l.fees_and_bonuses -= v);
    }
    for (id, v) in mine {
        *career.extra.contracts.image_paid.entry(id).or_insert(0) += v;
    }
    market::ai_renewals(world, career);
}

// ------------------------------------------------------- clauses at work

/// True on the day a contract's yearly rise falls due: each anniversary of
/// its start (1 July for contracts from before the career, which have no
/// start), while it runs.
fn rise_due(c: &crate::model::Contract, today: Date) -> bool {
    let (m, d, first) = match c.terms.started {
        Some(s) => (s.month, s.day.min(28), s.year + 1),
        None => (7, 1, i32::MIN),
    };
    today.month == m && today.day == d && today.year >= first && c.expires >= today
}

/// The club that holds a player's contract (the parent club while he is out on loan).
fn holder(p: &Player) -> Option<Id> {
    p.loan.as_ref().map(|l| l.parent_id).or(p.club_id)
}

/// Every day: yearly rises that fall due today, for every contract in the
/// world (they compound on the wage he is on).
pub fn daily(world: &mut World, career: &mut Career) {
    let today = career.date;
    let club = career.club_id;
    let mut notes = Vec::new();
    for p in world.players.iter_mut() {
        let mine = holder(p) == Some(club);
        let Some(c) = p.contract.as_mut() else { continue };
        let pct = c.terms.yearly_rise_pct;
        if pct == 0 || !rise_due(c, today) {
            continue;
        }
        let rise = (c.wage_weekly * i64::from(pct) / 100).max(0);
        c.wage_weekly += rise;
        if mine {
            notes.push(format!("{} gets his {}% yearly rise: now {}/wk.", p.person.full_name(), pct, market::money(c.wage_weekly)));
        }
    }
    if !notes.is_empty() && career.seat.at_club() {
        career.message("Club secretary", "Yearly pay rises", notes.join("\n"));
    }
}

/// The share of a loyalty bonus earned by `today`: the time served over the
/// contract's length (all of it once the contract has run its course).
pub fn loyalty_share(c: &crate::model::Contract, today: Date) -> f64 {
    if today > c.expires {
        return 1.0;
    }
    match c.terms.started {
        Some(s) => {
            let total = s.days_until(c.expires).max(1);
            (s.days_until(today) as f64 / total as f64).clamp(0.0, 1.0)
        }
        None => 0.0,
    }
}

/// How a contract with a loyalty bonus comes to an end.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ending {
    /// He saw it out: the whole bonus.
    Served,
    /// The club ended it early (a sale, a release, a new deal): the share he
    /// has earned, unless he forced the move himself.
    ByClub,
    /// He forced the move (his release clause): nothing.
    ByPlayer,
}

/// Pays what a contract's loyalty bonus owes as it ends, from the club that
/// holds it, and clears the bonus so it is never paid twice. A player who
/// handed in a transfer request forfeits it. Returns the amount paid.
pub fn settle_loyalty(world: &mut World, career: &mut Career, player: Id, ending: Ending) -> i64 {
    let today = career.date;
    let Some(p) = world.players.iter_mut().find(|p| p.id == player) else { return 0 };
    let club = holder(p);
    let name = p.person.full_name();
    let Some(c) = p.contract.as_mut() else { return 0 };
    let bonus = c.terms.loyalty_bonus;
    if bonus <= 0 {
        return 0;
    }
    c.terms.loyalty_bonus = 0;
    let asked_out = career.extra.deals.requests.iter().any(|r| r.player == player && c.terms.started.is_none_or(|s| r.date >= s));
    let share = match ending {
        Ending::Served => 1.0,
        Ending::ByClub if asked_out => 0.0,
        Ending::ByClub => loyalty_share(c, today),
        Ending::ByPlayer => 0.0,
    };
    let amount = (bonus as f64 * share).round() as i64;
    let Some(club) = club else { return 0 };
    if amount > 0 {
        crate::career::credit(world, career, club, -amount, |l, v| l.fees_and_bonuses -= v);
    }
    if club == career.club_id && career.seat.at_club() {
        let body = if amount > 0 {
            format!("{name}'s loyalty bonus is paid: {} of {}.", market::money(amount), market::money(bonus))
        } else {
            format!("{name} forfeits his {} loyalty bonus: he pushed for the move.", market::money(bonus))
        };
        career.message("Club secretary", "Loyalty bonus", body);
    }
    amount
}

/// Extends a contract by `years` from its end (contracts end on 30 June).
fn extend(c: &mut crate::model::Contract, years: u8) {
    c.expires = Date::new(c.expires.year + i32::from(years), 6, 30);
}

/// At the end of a contract: the player takes up his own option when he
/// would do no better elsewhere (30 or over, or paid at least the going rate
/// for his level), and a club run by the AI takes up its option on a player
/// it would keep. The career club's option lapses here if the manager did
/// not use it in time. Returns a line when the contract was extended.
pub fn options_at_expiry(world: &mut World, career: &Career, idx: usize, club: Id, user: Id, median: u8) -> Option<String> {
    let today = career.date;
    let tier = world.club(club).map(|c| c.tier).unwrap_or(4);
    let age = world.age(&world.players[idx].person);
    let going_rate = crate::career::economy::going_wage(world, club, tier, world.players[idx].ability);
    let p = &mut world.players[idx];
    let name = p.person.full_name();
    let ability = p.ability;
    let pos = p.position;
    let c = p.contract.as_mut()?;
    let k = &mut c.terms.clauses;
    if k.player_option_years > 0 {
        let years = k.player_option_years;
        if age >= 30 || c.wage_weekly >= going_rate {
            k.player_option_years = 0;
            k.club_option_years = 0;
            extend(c, years);
            return Some(format!("{name} takes up his option: his contract now runs to {}.", ends(c.expires)));
        }
        k.player_option_years = 0;
    }
    if k.club_option_years > 0 {
        let years = k.club_option_years;
        k.club_option_years = 0;
        let user_decides = club == user && career.seat.trades();
        let max_age = if pos == crate::model::Position::GK {
            37
        } else if ability >= median.saturating_add(4) {
            35
        } else {
            33
        };
        if !user_decides && age < max_age && ability + 6 >= median && c.expires < today {
            extend(c, years);
            return Some(format!("The club takes up its option on {name}: his contract now runs to {}.", ends(c.expires)));
        }
    }
    None
}

/// The manager takes up the club's option on a player in the last season of
/// his contract.
pub fn use_option(world: &mut World, career: &mut Career, player: Id) -> Result<String, String> {
    if !career.seat.trades() || career.sacked {
        return Err("Whoever runs the club's contracts does this.".into());
    }
    let club = career.club_id;
    let last_day = career.season.rollover;
    if market::has_pre_contract(career, player) {
        return Err("He has already agreed a pre-contract with another club.".into());
    }
    let p = world.players.iter_mut().find(|p| p.id == player && holder(p) == Some(club)).ok_or("He is not your player.")?;
    let name = p.person.full_name();
    let c = p.contract.as_mut().ok_or("He has no contract.")?;
    let years = c.terms.clauses.club_option_years;
    if years == 0 {
        return Err("The club holds no option on his contract.".into());
    }
    if c.expires > last_day {
        return Err("The option can only be taken up in the last season of his contract.".into());
    }
    c.terms.clauses.club_option_years = 0;
    extend(c, years);
    Ok(format!("The club takes up its option on {name}: his contract now runs to {}.", ends(c.expires)))
}

/// "30 Jun 2028".
fn ends(d: Date) -> String {
    format!("{} {}", crate::talk::day_text(d), d.year)
}

fn bonuses(p: &Player) -> String {
    let Some(c) = &p.contract else { return "-".into() };
    let t = &c.terms;
    let mut v = Vec::new();
    if t.appearance_bonus > 0 {
        v.push(format!("{} a game", market::money(t.appearance_bonus)));
    }
    if t.goal_bonus > 0 {
        v.push(format!("{} a goal", market::money(t.goal_bonus)));
    }
    if t.assist_bonus > 0 {
        v.push(format!("{} an assist", market::money(t.assist_bonus)));
    }
    if t.clean_sheet_bonus > 0 {
        v.push(format!("{} a clean sheet", market::money(t.clean_sheet_bonus)));
    }
    if t.loyalty_bonus > 0 {
        v.push(format!("{} loyalty", market::money(t.loyalty_bonus)));
    }
    if t.yearly_rise_pct > 0 {
        v.push(format!("{}% a year", t.yearly_rise_pct));
    }
    if v.is_empty() {
        "None".into()
    } else {
        v.join(", ")
    }
}

fn clauses(p: &Player, today: Date) -> String {
    let Some(c) = &p.contract else { return "-".into() };
    let k = &c.terms.clauses;
    let mut v = Vec::new();
    if let Some(r) = c.release_clause {
        v.push(format!("Release {}", market::money(r)));
    }
    if let Some(r) = k.release_foreign {
        v.push(format!("Abroad {}", market::money(r)));
    }
    if let Some(r) = k.release_higher_division {
        v.push(format!("Higher division {}", market::money(r)));
    }
    if let Some(r) = k.release_on_relegation {
        v.push(format!("Relegation release {}", market::money(r)));
    }
    if let Some(r) = k.release_non_promotion {
        v.push(format!("Non-promotion release {}", market::money(r)));
    }
    if let Some(r) = k.release_international {
        v.push(format!("International release {}", market::money(r)));
    }
    if let Some(r) = k.live_release.filter(|_| k.live_release_until.is_none_or(|d| d >= today)) {
        v.push(format!("Active release {}", market::money(r)));
    }
    if k.promotion_rise_pct > 0 {
        v.push(format!("+{}% if promoted", k.promotion_rise_pct));
    }
    if k.relegation_cut_pct > 0 {
        v.push(format!("-{}% if relegated", k.relegation_cut_pct));
    }
    if k.club_option_years > 0 {
        v.push(format!("Club option +{}y", k.club_option_years));
    }
    if k.player_option_years > 0 {
        v.push(format!("Player option +{}y", k.player_option_years));
    }
    if v.is_empty() {
        "None".into()
    } else {
        v.join(", ")
    }
}

fn status_label(s: Status) -> (&'static str, &'static str) {
    match s {
        Status::Draft => ("Draft", ""),
        Status::Countered => ("Counteroffer waiting", "ok"),
        Status::Agreed => ("Agreed, sign it", "good"),
        Status::Signed => ("Signed", "good"),
        Status::Collapsed => ("Collapsed", "bad"),
        Status::Expired => ("Lapsed", "bad"),
        Status::Withdrawn => ("Withdrawn", "bad"),
    }
}

pub fn page(world: &World, career: &Career) -> Page {
    let club = career.club_id;
    let Some(c) = world.club(club) else { return Page::default() };
    let trades = career.seat.trades();
    let mut squad: Vec<&Player> = world.squad(club).filter(|p| p.contract.is_some() && p.loan.is_none()).collect();
    squad.sort_by(|a, b| b.contract.as_ref().map(|c| c.wage_weekly).cmp(&a.contract.as_ref().map(|c| c.wage_weekly)).then(a.id.cmp(&b.id)));
    let (pw, sw) = market::weekly_wages(world, club);
    let season_end = career.season.rollover;
    let expiring = squad.iter().filter(|p| p.contract.as_ref().is_some_and(|c| c.expires <= season_end)).count();
    let same_year = career.extra.contracts.year == career.season.year;
    let image_total: i64 = if same_year { career.extra.contracts.image_paid.values().sum() } else { 0 };
    let agent_total: i64 = career.extra.contracts.agent_fees.iter().filter(|f| f.date >= Date::new(career.season.year, 7, 1)).map(|f| f.amount).sum();
    let transfer_agent: i64 = career
        .market
        .deals
        .iter()
        .filter(|d| d.to == club && d.created >= Date::new(career.season.year, 7, 1) && d.stage == market::Stage::Done)
        .map(|d| d.agent_fee)
        .sum();

    let negotiate = |p: &Player| -> Option<crate::career::pages::Action> {
        if !trades {
            return None;
        }
        Some(act("Negotiate", "negotiate").arg("player", p.id).tip("Open contract talks: wage, length, bonuses, clauses, image rights and the agent's fee."))
    };

    // ---- overview
    let top: Vec<Row> = squad
        .iter()
        .take(8)
        .map(|p| {
            let k = p.contract.as_ref().unwrap();
            row(vec![pcell(world, p.id), cell(format!("{}/wk", market::money(k.wage_weekly))), cell(ends(k.expires))])
        })
        .collect();
    let overview = vec![
        cards(
            "",
            vec![
                card("Wage bill", format!("{}/wk", market::money(pw + sw)), format!("Budget {}/wk", market::money(c.finances.wage_budget_weekly))).tone(if pw + sw > c.finances.wage_budget_weekly { "bad" } else { "good" }),
                card("Ending this season", expiring.to_string(), "Contracts that run out in the summer").tone(if expiring > 0 { "ok" } else { "" }),
                card("Agents' fees this season", market::money(agent_total + transfer_agent), "Renewals and signings"),
                card("Image rights paid", market::money(image_total), "This season, monthly to the players"),
            ],
        ),
        table("Highest earners", &["Player", "Wage", "Contract ends"], top, "No contracts."),
        note("Every contract can carry a signing-on fee, an agent's fee, bonuses for appearances, goals, assists and clean sheets, a yearly rise, a loyalty bonus, release clauses (for anyone, clubs abroad or clubs in a higher division), a rise or cut on promotion and relegation, extra-year options, and a share of image rights the player keeps."),
    ];

    // ---- every contract
    let rows: Vec<Row> = squad
        .iter()
        .map(|p| {
            let k = p.contract.as_ref().unwrap();
            let ends_soon = k.expires <= season_end;
            let mut r = row(vec![
                pcell(world, p.id),
                cell(format!("{:?}", p.position)),
                cell(format!("{}/wk", market::money(k.wage_weekly))),
                cell(ends(k.expires)).tone(if ends_soon { "bad" } else { "" }),
                cell(bonuses(p)),
                cell(clauses(p, career.date)),
                cell(if k.terms.clauses.image_rights_pct > 0 { format!("{}%", k.terms.clauses.image_rights_pct) } else { "-".into() }),
            ]);
            if let Some(a) = negotiate(p) {
                r = r.act(a);
            }
            r
        })
        .collect();
    let all = vec![table("Squad contracts", &["Player", "Pos", "Wage", "Ends", "Bonuses", "Clauses", "Image rights"], rows, "No contracts.")];

    // ---- talks
    let talks: Vec<Row> = career
        .talk
        .negotiations
        .iter()
        .rev()
        .take(30)
        .map(|n| {
            let (s, tone) = status_label(n.status);
            let mut r = row(vec![
                pcell(world, n.player),
                cell(match n.about {
                    negotiate::About::Renewal => "New contract",
                    negotiate::About::Transfer { .. } => "Transfer terms",
                }),
                cell(n.rep_name.clone()),
                cell(s).tone(tone),
                cell(n.ask.summary()),
                cell(if n.live() { crate::talk::day_text(n.deadline) } else { "-".into() }),
            ]);
            if n.live() && trades {
                r = r.act(act("Open", "open_negotiation").arg("id", n.id).primary());
            }
            r
        })
        .collect();
    let talks_tab = vec![table(
        "Contract talks",
        &["Player", "About", "Talking to", "Status", "Their terms", "Deadline"],
        talks,
        "No contract talks yet. Use Negotiate on the contracts tab.",
    )];

    // ---- expiring
    let exp: Vec<Row> = squad
        .iter()
        .filter(|p| p.contract.as_ref().is_some_and(|k| k.expires <= season_end.add_days(365)))
        .map(|p| {
            let k = p.contract.as_ref().unwrap();
            let mut r = row(vec![
                pcell(world, p.id),
                cell(format!("{}", world.age(&p.person))),
                cell(format!("{}/wk", market::money(k.wage_weekly))),
                cell(ends(k.expires)).tone(if k.expires <= season_end { "bad" } else { "ok" }),
                cell(market::renewal_blocker(world, career, p.id).unwrap_or_else(|| "Open to talks".into())),
            ]);
            if let Some(a) = negotiate(p) {
                r = r.act(a);
            }
            r
        })
        .collect();
    let exp_tab = vec![
        note("Players whose contracts end this season or next. A player in the last year can talk to other clubs from January."),
        table("Ending soon", &["Player", "Age", "Wage", "Ends", "Will he talk?"], exp, "No contracts end in the next two seasons."),
    ];

    // ---- image rights and agents
    let mut owned: Vec<&Player> = world.players.iter().filter(|p| holder(p) == Some(club) && p.contract.is_some()).collect();
    owned.sort_by(|a, b| b.contract.as_ref().map(|c| c.wage_weekly).cmp(&a.contract.as_ref().map(|c| c.wage_weekly)).then(a.id.cmp(&b.id)));
    let mut img: Vec<Row> = owned
        .iter()
        .filter_map(|p| {
            let v = image_weekly(world, p);
            let pct = p.contract.as_ref().map(|k| k.terms.clauses.image_rights_pct).unwrap_or(0);
            (v > 0.0 || pct > 0).then(|| {
                row(vec![
                    pcell(world, p.id),
                    cell(format!("{}/wk", market::money(v.round() as i64))),
                    cell(if pct > 0 { format!("{pct}%") } else { "Club keeps all".into() }),
                    cell(market::money((v * 52.0 / 12.0 * f64::from(pct) / 100.0).round() as i64)),
                    cell(market::money(if same_year { career.extra.contracts.image_paid.get(&p.id).copied().unwrap_or(0) } else { 0 })),
                ])
            })
        })
        .collect();
    img.truncate(40);
    let fees: Vec<Row> = career
        .extra
        .contracts
        .agent_fees
        .iter()
        .rev()
        .take(20)
        .map(|f| row(vec![cell(crate::talk::day_text(f.date)), pcell(world, f.player), cell(market::money(f.amount))]))
        .collect();
    let money_tab = vec![
        note("Well-known players are worth money to the club's commercial side. The share of that a player keeps (agreed in his contract) is paid to him every month."),
        table("Image rights", &["Player", "Image worth", "Player keeps", "A month", "Paid this season"], img, "Nobody in the squad is famous enough for image rights to matter."),
        table("Agents' fees on new contracts", &["Date", "Player", "Fee"], fees, "No agents' fees paid on renewals yet."),
        facts("This season", vec![fact("Agents' fees on renewals", market::money(agent_total)), fact("Agents' fees on signings", market::money(transfer_agent))]),
    ];

    Page {
        key: "contracts".into(),
        title: "Contracts".into(),
        intro: "Every contract at the club: wages, bonuses, release clauses, options and image rights, the talks under way, and what agents are paid.".into(),
        tabs: vec![
            tab("overview", "Overview", overview),
            tab("all", "Squad contracts", all),
            tab("talks", "Talks", talks_tab)
                .badge(career.talk.negotiations.iter().filter(|n| n.live() && matches!(n.status, Status::Countered | Status::Agreed)).count()),
            tab("ending", "Ending soon", exp_tab),
            tab("money", "Image rights and agents", money_tab),
        ],
    }
}

pub fn run(_world: &mut World, _career: &mut Career, command: &str, _args: &Value) -> Result<String, String> {
    // Talks open in their own window (see the "negotiate" and
    // "open_negotiation" actions, handled by the screen).
    Err(format!("The contracts page has no command {command}."))
}

pub fn badge(career: &Career) -> usize {
    career.talk.negotiations.iter().filter(|n| n.live() && matches!(n.status, Status::Countered | Status::Agreed)).count()
}
