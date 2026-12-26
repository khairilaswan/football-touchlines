//! The deal room: offering players to other clubs, transfer requests, the
//! list of what the club is looking for, trials for free agents, contract
//! clauses and deadline day.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::career::pages::{self, act, ccell, cell, fact, facts, money_input, note, number, pcell, row, select, tab, table, Block, Page};
use crate::career::{market, Career};
use crate::date::Date;
use crate::model::{Id, Player, Position, SquadRole, World};
use crate::rng::{hash_str, Rng};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Request {
    pub player: Id,
    pub date: Date,
    pub reason: String,
    /// "" waiting, "accepted", "refused", "promised".
    #[serde(default)]
    pub answer: String,
    #[serde(default)]
    pub answered: Option<Date>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Need {
    pub id: u32,
    pub position: Position,
    pub max_age: u8,
    pub max_fee: i64,
    /// Players already put forward for this need.
    #[serde(default)]
    pub suggested: Vec<Id>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Trial {
    pub player: Id,
    pub from: Date,
    pub until: Date,
    #[serde(default)]
    pub report: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Deals {
    #[serde(default)]
    pub requests: Vec<Request>,
    #[serde(default)]
    pub needs: Vec<Need>,
    #[serde(default)]
    pub next_need: u32,
    #[serde(default)]
    pub trials: Vec<Trial>,
    /// When each player was last offered round.
    #[serde(default)]
    pub offered: Vec<(Id, Date)>,
    #[serde(default)]
    pub deadline_noted: Option<Date>,
}

crate::knobs! {
    KNOBS in "deals", group "transfers", section "Trials and needs";
    pub TRIAL_DAYS: i64 = 14;
    pub MAX_TRIALS: usize = 3;
    pub MAX_NEEDS: usize = 5;
}

fn can(career: &Career) -> bool {
    career.seat.trades() && !career.sacked
}

fn first_eleven(world: &World, club: Id) -> f64 {
    let mut a: Vec<f64> = world.squad(club).filter(|p| p.squad == SquadRole::Senior).map(|p| f64::from(p.ability)).collect();
    a.sort_by(|x, y| y.total_cmp(x));
    let top: Vec<f64> = a.into_iter().take(11).collect();
    if top.is_empty() {
        40.0
    } else {
        top.iter().sum::<f64>() / top.len() as f64
    }
}

// ------------------------------------------------------------ offer round

/// Offers a player to the clubs he would suit; those with the money bid.
pub fn offer_round(world: &mut World, career: &mut Career, player: Id) -> Result<String, String> {
    if !can(career) {
        return Err("Whoever runs the club's transfers offers players out.".into());
    }
    let p = world.player(player).filter(|p| p.club_id == Some(career.club_id) && p.loan.is_none()).ok_or("He is not yours to sell.")?.clone();
    let name = p.person.full_name();
    if market::window_closes(career.date).is_none() {
        return Err("Clubs can only bid while the transfer window is open.".into());
    }
    if market::busy(career, player) {
        return Err(format!("{name} already has a move agreed."));
    }
    let today = career.date;
    if career.extra.deals.offered.iter().any(|(id, d)| *id == player && d.days_until(today) < 7) {
        return Err(format!("{name} was offered round less than a week ago. Give the clubs time."));
    }
    career.extra.deals.offered.retain(|(id, _)| *id != player);
    career.extra.deals.offered.push((player, today));
    // Clubs where he would at least compete for a place, nearest fit first.
    let mut clubs: Vec<(i64, Id)> = world
        .clubs
        .iter()
        .filter(|c| c.id != career.club_id)
        .filter_map(|c| {
            let gap = f64::from(p.ability) - first_eleven(world, c.id);
            (-5.0..=12.0).contains(&gap).then_some(((gap.abs() * 10.0) as i64, c.id))
        })
        .collect();
    clubs.sort();
    let mut bids = Vec::new();
    for (_, club) in clubs.into_iter().take(25) {
        if bids.len() >= 3 {
            break;
        }
        if market::ai_bid(world, career, club, player).is_ok() {
            bids.push(world.club(club).map(|c| c.name.clone()).unwrap_or_default());
        }
    }
    career.talk.shift_mood(player, -2);
    Ok(if bids.is_empty() {
        format!("{name} was offered round, but no club with the money wants him at his price. He knows he was offered.")
    } else {
        format!("{name} was offered round. Bids are in from: {}. See the Transfers screen.", bids.join(", "))
    })
}

// ------------------------------------------------------------ requests

fn wants_out(world: &World, career: &Career, p: &Player) -> Option<String> {
    let mood = career.talk.mood(p.id);
    let h = &p.hidden.personality;
    let club_rep = world.club(career.club_id).map(|c| c.reputation).unwrap_or(50);
    if mood <= -55 {
        Some("He is deeply unhappy at the club.".into())
    } else if h.ambition >= 75 && p.reputation.current > club_rep.saturating_add(18) && mood <= -10 && h.loyalty < 60 {
        Some("He believes he has outgrown the club.".into())
    } else {
        None
    }
}

pub fn answer(world: &mut World, career: &mut Career, player: Id, how: &str) -> Result<String, String> {
    if !can(career) {
        return Err("Whoever runs the club's transfers answers transfer requests.".into());
    }
    let today = career.date;
    let name = world.player(player).map(|p| p.person.full_name()).ok_or("No such player.")?;
    let loyal = world.player(player).map(|p| p.hidden.personality.loyalty).unwrap_or(50);
    let r = career.extra.deals.requests.iter_mut().find(|r| r.player == player && r.answer.is_empty()).ok_or("He has no request waiting.")?;
    r.answered = Some(today);
    let text = match how {
        "accept" => {
            r.answer = "accepted".into();
            let loan = career.market.loan_listed.contains(&player);
            market::set_listing(world, career, player, true, loan)?;
            career.talk.shift_mood(player, 10);
            format!("{name} thanks you. He is on the transfer list and will give his all until he goes.")
        }
        "refuse" => {
            r.answer = "refused".into();
            let d = if loyal >= 60 { -4 } else { -10 };
            career.talk.shift_mood(player, d);
            format!("{name} is told he is going nowhere. {}", if loyal >= 60 { "He accepts it, for now." } else { "He is furious." })
        }
        "promise" => {
            r.answer = "promised".into();
            career.talk.shift_mood(player, 4);
            format!("{name} agrees to wait until the end of the season, when you will look at it again.")
        }
        _ => return Err("Unknown answer.".into()),
    };
    Ok(text)
}

// ------------------------------------------------------------ needs

pub fn add_need(career: &mut Career, position: Position, max_age: u8, max_fee: i64) -> Result<String, String> {
    if !can(career) {
        return Err("Whoever runs the club's transfers sets what the club is looking for.".into());
    }
    if career.extra.deals.needs.len() >= MAX_NEEDS() {
        return Err(format!("The board keeps the list to {MAX_NEEDS} at a time.", MAX_NEEDS = MAX_NEEDS()));
    }
    career.extra.deals.next_need += 1;
    let id = career.extra.deals.next_need;
    career.extra.deals.needs.push(Need { id, position, max_age: max_age.clamp(16, 40), max_fee: max_fee.max(0), suggested: vec![] });
    Ok("Added. Agents and your scouts will put names forward each week.".into())
}

fn candidates(world: &World, career: &Career, n: &Need, count: usize) -> Vec<Id> {
    let level = first_eleven(world, career.club_id);
    let reg_snap = super::registration::club_snapshot(world, career, career.club_id);
    let mut v: Vec<(i64, Id)> = world
        .players
        .iter()
        .filter(|p| p.club_id != Some(career.club_id) && (p.position == n.position || p.other_positions.contains(&n.position)))
        .filter(|p| world.age(&p.person) <= u32::from(n.max_age) && !n.suggested.contains(&p.id))
        .filter(|p| p.loan.is_none() && f64::from(p.ability) >= level - 6.0)
        .filter(|p| {
            p.club_id.is_none()
                || market::asking_price_for(world, career, p, career.club_id)
                    .min(market::binding_fee(world, career, p, career.club_id).unwrap_or(i64::MAX))
                    <= n.max_fee
        })
        // Players far above the club would not come.
        .filter(|p| f64::from(p.ability) <= level + 12.0)
        .filter(|p| !matches!(super::registration::permit(world, career, career.club_id, p), super::registration::Permit::Refused(_)))
        .filter(|p| super::registration::target_fit(world, &reg_snap, career.club_id, p).is_some())
        .map(|p| (-(i64::from(p.ability) * 10 + i64::from(p.hidden.potential)), p.id))
        .collect();
    v.sort();
    v.into_iter().take(count).map(|x| x.1).collect()
}

// ------------------------------------------------------------ trials

pub fn trial(world: &World, career: &mut Career, player: Id) -> Result<String, String> {
    if !can(career) {
        return Err("Whoever runs the club's transfers invites players on trial.".into());
    }
    let p = world.player(player).ok_or("No such player.")?;
    let name = p.person.full_name();
    if p.club_id.is_some() {
        return Err(format!("{name} has a club. Only players without one come on trial."));
    }
    let today = career.date;
    if career.extra.deals.trials.iter().any(|t| t.player == player && (t.report.is_empty() || t.until.days_until(today) < 90)) {
        return Err(format!("{name} has already been on trial here recently."));
    }
    if career.extra.deals.trials.iter().filter(|t| t.report.is_empty()).count() >= MAX_TRIALS() {
        return Err(format!("The club takes {MAX_TRIALS} trialists at a time.", MAX_TRIALS = MAX_TRIALS()));
    }
    career.extra.deals.trials.push(Trial { player, from: today, until: today.add_days(TRIAL_DAYS()), report: String::new() });
    Ok(format!("{name} joins training for two weeks. The coaches will report when the trial ends."))
}

fn trial_report(world: &World, career: &Career, p: &Player) -> String {
    let level = first_eleven(world, career.club_id);
    let gap = f64::from(p.ability) - level;
    let age = world.age(&p.person);
    let now = if gap >= 3.0 {
        "He would walk into the first eleven."
    } else if gap >= -2.0 {
        "He is good enough to start for us."
    } else if gap >= -7.0 {
        "He would be a squad player."
    } else {
        "He is not at the level we need."
    };
    let room = i32::from(p.hidden.potential) - i32::from(p.ability);
    let later = if age <= 23 && room >= 12 {
        " There is a lot more to come from him."
    } else if age <= 25 && room >= 6 {
        " He can still improve a little."
    } else if age >= 31 {
        " At his age he will not get better."
    } else {
        ""
    };
    let h = &p.hidden.personality;
    let character = if h.professionalism >= 70 {
        " First in every morning; a model professional."
    } else if h.professionalism < 35 {
        " The coaches are not sure about his attitude."
    } else {
        ""
    };
    let fit = if p.hidden.injury_proneness >= 70 { " The physios worry about how often he has been injured." } else { "" };
    format!("{now}{later}{character}{fit}")
}

// ------------------------------------------------------------ clauses

fn clause_cost(clause: i64) -> i64 {
    market::round_fee(clause as f64 * 0.08).max(1_000)
}

pub fn buy_out(world: &mut World, career: &mut Career, player: Id) -> Result<String, String> {
    if !can(career) {
        return Err("Whoever runs the club's contracts does this.".into());
    }
    if market::has_pre_contract(career, player) {
        return Err("He has already agreed a pre-contract with another club.".into());
    }
    let club = career.club_id;
    let mood = career.talk.mood(player);
    let balance = world.club(club).map(|c| c.finances.balance).unwrap_or(0);
    let p = world
        .players
        .iter_mut()
        .find(|p| p.id == player && p.club_id == Some(club) && p.loan.is_none())
        .ok_or("He is not your player.")?;
    let name = p.person.full_name();
    let c = p.contract.as_mut().ok_or("He has no contract.")?;
    let clause = c.release_clause.ok_or("His contract has no release clause.")?;
    let cost = clause_cost(clause);
    if mood < -20 || p.hidden.personality.ambition >= 80 {
        return Err(format!(
            "{name} will not give up his release clause{}.",
            if mood < -20 { " while he is unhappy here" } else { "; it is his way out to a bigger club" }
        ));
    }
    if balance < cost {
        return Err(format!("The club cannot afford the {} he wants for it.", market::money(cost)));
    }
    c.release_clause = None;
    if let Some(k) = world.clubs.iter_mut().find(|c| c.id == club) {
        k.finances.balance -= cost;
    }
    if let Some(cs) = career.clubs.get_mut(&club) {
        cs.ledger.fees_and_bonuses += cost;
    }
    Ok(format!("{name} has given up his release clause for a payment of {}.", market::money(cost)))
}

pub fn add_option(world: &mut World, career: &mut Career, player: Id) -> Result<String, String> {
    if !can(career) {
        return Err("Whoever runs the club's contracts does this.".into());
    }
    if market::has_pre_contract(career, player) {
        return Err("He has already agreed a pre-contract with another club.".into());
    }
    let club = career.club_id;
    let mood = career.talk.mood(player);
    let avail_room = market::available_wage_room(world, career, club);
    let p = world
        .players
        .iter_mut()
        .find(|p| p.id == player && p.club_id == Some(club) && p.loan.is_none())
        .ok_or("He is not your player.")?;
    let name = p.person.full_name();
    let c = p.contract.as_mut().ok_or("He has no contract.")?;
    if c.terms.clauses.club_option_years >= 1 {
        return Err("The club already holds an option on his contract.".into());
    }
    if mood < -10 {
        return Err(format!("{name} will not sign anything while he is unhappy."));
    }
    let rise = (c.wage_weekly * 5 / 100 / 10 * 10).max(10);
    if rise > avail_room {
        return Err("There is no room in the wage budget for the rise he wants.".into());
    }
    c.wage_weekly += rise;
    c.terms.clauses.club_option_years = 1;
    Ok(format!("{name} has agreed: the club may extend his contract by a year, for a rise of {} a week.", market::money(rise)))
}

// ------------------------------------------------------------ daily

pub fn daily(world: &mut World, career: &mut Career) {
    if !career.seat.at_club() || career.sacked {
        return;
    }
    let today = career.date;
    let club = career.club_id;
    // Trials that end, or whose player signed elsewhere.
    let ending: Vec<Id> = career
        .extra
        .deals
        .trials
        .iter()
        .filter(|t| t.report.is_empty() && (t.until <= today || world.player(t.player).is_none_or(|p| p.club_id.is_some())))
        .map(|t| t.player)
        .collect();
    for id in ending {
        let (report, name) = match world.player(id) {
            Some(p) if p.club_id.is_none() => (trial_report(world, career, p), p.person.full_name()),
            Some(p) if p.club_id == Some(club) => ("He signed for the club.".to_string(), p.person.full_name()),
            Some(p) => ("He signed for another club before the trial ended.".to_string(), p.person.full_name()),
            None => ("He has left the game.".to_string(), "The trialist".to_string()),
        };
        if let Some(t) = career.extra.deals.trials.iter_mut().find(|t| t.player == id) {
            t.report = report.clone();
        }
        career.message("Coaching staff", &format!("Trial report: {name}"), format!("{name}'s trial is over. {report}"));
    }
    if career.extra.deals.trials.len() > 30 {
        career.extra.deals.trials.remove(0);
    }
    // Deadline day and the day before.
    if let Some(close) = market::window_closes(today) {
        if career.seat.trades() && today.days_until(close) <= 1 && career.extra.deals.deadline_noted != Some(today) {
            career.extra.deals.deadline_noted = Some(today);
            let open = career.market.deals.iter().filter(|d| d.open()).count();
            if today == close {
                career.message("Club secretary", "Deadline day", format!("The transfer window shuts at the end of today. {open} of our deals are still open; anything not agreed tonight waits until the next window. See Deal room, Deadline day."));
            } else {
                career.message("Club secretary", "The window shuts tomorrow", format!("Tomorrow is deadline day. {open} of our deals are still open."));
            }
        }
    }
    if today.weekday() != 0 {
        return;
    }
    // Monday: new transfer requests, and names for the wanted list.
    let waiting: Vec<Id> =
        career.extra.deals.requests.iter().filter(|r| r.answer.is_empty() || r.answered.is_some_and(|d| d.days_until(today) < 120)).map(|r| r.player).collect();
    let mut rng = Rng::new(career.seed ^ hash_str(&format!("requests-{today}")));
    let asks: Vec<(Id, String, String)> = world
        .squad(club)
        .filter(|p| p.squad == SquadRole::Senior && p.loan.is_none() && !waiting.contains(&p.id) && !career.market.listed.contains(&p.id))
        .filter_map(|p| wants_out(world, career, p).map(|why| (p.id, p.person.full_name(), why)))
        .collect();
    for (id, name, why) in asks {
        if !rng.chance(0.35) {
            continue;
        }
        career.extra.deals.requests.push(Request { player: id, date: today, reason: why.clone(), answer: String::new(), answered: None });
        if career.seat.trades() {
            career.message(&name, "Transfer request", format!("{name} has handed in a transfer request. {why} Answer it in the Deal room."));
        }
        crate::career::news::club_story(
            world,
            career,
            crate::career::news::Category::Transfer,
            &format!("{name} asks to leave"),
            &format!("{name} has handed in a transfer request."),
            55,
        );
    }
    // Requests are withdrawn when he is happy again, or gone.
    career.extra.deals.requests.retain(|r| world.player(r.player).is_some_and(|p| p.club_id == Some(club)));
    let moods: Vec<(Id, i8)> = career.extra.deals.requests.iter().map(|r| (r.player, career.talk.mood(r.player))).collect();
    for r in career.extra.deals.requests.iter_mut().filter(|r| r.answer.is_empty()) {
        if moods.iter().any(|(id, m)| *id == r.player && *m >= 10) {
            r.answer = "withdrawn".into();
            r.answered = Some(today);
        }
    }
    if career.extra.deals.requests.len() > 30 {
        career.extra.deals.requests.remove(0);
    }
    // Two new names for each need.
    let needs = career.extra.deals.needs.clone();
    let mut found = 0;
    for n in &needs {
        let ids = candidates(world, career, n, 2);
        found += ids.len();
        if let Some(x) = career.extra.deals.needs.iter_mut().find(|x| x.id == n.id) {
            x.suggested.extend(ids);
            if x.suggested.len() > 16 {
                let k = x.suggested.len() - 16;
                x.suggested.drain(0..k);
            }
        }
    }
    if found > 0 && career.seat.trades() {
        career.message(
            "Chief scout",
            "Names for the wanted list",
            format!("{found} new players have been put forward for what the club is looking for. See Deal room, Wanted."),
        );
    }
}

/// The promise to look again in the summer comes due.
pub fn season_end(career: &mut Career) {
    for r in career.extra.deals.requests.iter_mut().filter(|r| r.answer == "promised") {
        r.answer = String::new();
        r.answered = None;
        r.reason = "You promised to look at this again when the season ended.".into();
    }
}

pub fn badge(career: &Career) -> usize {
    if !career.seat.trades() {
        return 0;
    }
    career.extra.deals.requests.iter().filter(|r| r.answer.is_empty()).count()
}

fn pos_options() -> Vec<(String, String)> {
    Position::ALL.iter().map(|p| (format!("{p:?}"), format!("{p:?}"))).collect()
}

fn parse_pos(s: &str) -> Option<Position> {
    Position::ALL.into_iter().find(|p| format!("{p:?}") == s)
}

pub fn page(world: &World, career: &Career) -> Page {
    let d = &career.extra.deals;
    let ok = can(career);
    let club = career.club_id;
    let window = market::window_closes(career.date);
    // Requests.
    let reqs = d
        .requests
        .iter()
        .rev()
        .map(|r| {
            let waiting = r.answer.is_empty();
            let mut x = row(vec![
                cell(r.date.to_string()),
                pcell(world, r.player),
                cell(r.reason.clone()),
                cell(if waiting { "Waiting for your answer".to_string() } else { format!("{}{}", r.answer[..1].to_uppercase(), &r.answer[1..]) })
                    .tone(if waiting { "bad" } else { "" }),
            ]);
            if ok && waiting {
                x = x
                    .act(act("Accept", "answer").arg("player", r.player).arg("how", "accept").tip("He goes on the transfer list."))
                    .act(act("Wait until summer", "answer").arg("player", r.player).arg("how", "promise").tip("He asks again when the season ends."))
                    .act(act("Refuse", "answer").arg("player", r.player).arg("how", "refuse").danger());
            }
            x
        })
        .collect();
    // Offer round: listed players first.
    let mut mine: Vec<&Player> = world.squad(club).filter(|p| p.squad == SquadRole::Senior && p.loan.is_none()).collect();
    mine.sort_by_key(|p| (!career.market.listed.contains(&p.id), std::cmp::Reverse(p.ability), p.id));
    let offer = mine
        .iter()
        .take(30)
        .map(|p| {
            let last = d.offered.iter().find(|(id, _)| *id == p.id).map(|x| x.1);
            let mut x = row(vec![
                pcell(world, p.id),
                cell(format!("{:?}", p.position)),
                cell(world.age(&p.person).to_string()),
                cell(market::money(market::asking_price(world, career, p))),
                cell(if career.market.listed.contains(&p.id) { "Transfer listed" } else { "" }).tone("ok"),
                cell(last.map(|d| d.to_string()).unwrap_or_default()),
            ]);
            if ok {
                x = x.act(
                    act("Offer to clubs", "offer")
                        .arg("player", p.id)
                        .confirm("Clubs he would suit are told he is available at his asking price. He will know. Go ahead?")
                        .off(window.is_none().then(|| "The transfer window is shut.".to_string())),
                );
            }
            x
        })
        .collect();
    // Needs.
    let mut wanted: Vec<Block> = vec![note("Tell the market what the club is looking for. Each week agents and your scouts put forward players who fit, at or under your price; add the ones you like to the shortlist and bid from the Transfers screen.")];
    if ok {
        wanted.push(crate::career::pages::actions(
            "",
            vec![act("Add to the wanted list", "need")
                .input(select("position", "Position", pos_options(), "ST"))
                .input(number("max_age", "Oldest age", 28, 16, 40))
                .input(money_input("max_fee", "Most you would pay", market::available_transfer_budget(world, career, club)))
                .primary()],
        ));
    }
    for n in &d.needs {
        let rows = n
            .suggested
            .iter()
            .rev()
            .filter_map(|id| world.player(*id))
            .map(|p| {
                let listed = career.market.shortlist.contains(&p.id);
                let price = market::asking_price_for(world, career, p, club).min(market::binding_fee(world, career, p, club).unwrap_or(i64::MAX));
                let mut x = row(vec![
                    pcell(world, p.id),
                    cell(world.age(&p.person).to_string()),
                    p.club_id.map(|c| ccell(world, c)).unwrap_or_else(|| cell("Free agent").tone("good")),
                    cell(if p.club_id.is_none() { "Free".to_string() } else { market::money(price) }),
                    cell(if listed { "On your shortlist" } else { "" }).tone("good"),
                ]);
                if ok && !listed {
                    x = x.act(act("Shortlist", "shortlist").arg("player", p.id));
                }
                if ok && p.club_id.is_none() {
                    x = x.act(act("Trial", "trial").arg("player", p.id));
                }
                x
            })
            .collect();
        wanted.push(table(
            &format!("{:?}, up to {} years old, up to {}", n.position, n.max_age, market::money(n.max_fee)),
            &["Player", "Age", "Club", "Asking price", ""],
            rows,
            "No names yet. The first arrive on Monday.",
        ));
        if ok {
            wanted.push(crate::career::pages::actions("", vec![act("Remove this from the wanted list", "drop_need").arg("id", n.id)]));
        }
    }
    // Trials.
    let trials = d
        .trials
        .iter()
        .rev()
        .map(|t| {
            row(vec![
                pcell(world, t.player),
                cell(t.from.to_string()),
                cell(t.until.to_string()),
                cell(if t.report.is_empty() { "Training with the squad".to_string() } else { t.report.clone() }),
            ])
        })
        .collect();
    let today = career.date;
    let mut free: Vec<&Player> = world
        .players
        .iter()
        .filter(|p| {
            p.club_id.is_none() && !d.trials.iter().any(|t| t.player == p.id && (t.report.is_empty() || t.until.days_until(today) < 90))
        })
        .collect();
    let level = first_eleven(world, club);
    free.retain(|p| (f64::from(p.ability) - level).abs() <= 14.0);
    free.sort_by_key(|p| (std::cmp::Reverse(p.reputation.current), p.id));
    let free_rows = free
        .iter()
        .take(20)
        .map(|p| {
            let mut x = row(vec![
                pcell(world, p.id),
                cell(format!("{:?}", p.position)),
                cell(world.age(&p.person).to_string()),
                cell(world.nation_name(&p.person.nationality)),
            ]);
            if ok {
                x = x.act(act("Invite on trial", "trial").arg("player", p.id));
            }
            x
        })
        .collect();
    // Clauses.
    let clauses = mine
        .iter()
        .filter_map(|p| p.contract.as_ref().map(|c| (p, c)))
        .map(|(p, c)| {
            let k = &c.terms.clauses;
            let mut extra = Vec::new();
            if k.promotion_rise_pct > 0 {
                extra.push(format!("{}% rise on promotion", k.promotion_rise_pct));
            }
            if k.relegation_cut_pct > 0 {
                extra.push(format!("{}% cut on relegation", k.relegation_cut_pct));
            }
            for (label, v) in [
                ("abroad", k.release_foreign),
                ("higher division", k.release_higher_division),
                ("after relegation", k.release_on_relegation),
                ("if not promoted", k.release_non_promotion),
                ("continental clubs", k.release_international),
            ] {
                if let Some(v) = v {
                    extra.push(format!("release for {label}: {}", market::money(v)));
                }
            }
            if let (Some(v), Some(until)) = (k.live_release, k.live_release_until) {
                if career.date <= until {
                    extra.push(format!("release open to anyone until {}: {}", crate::talk::day_text(until), market::money(v)));
                }
            }
            if k.player_option_years > 0 {
                extra.push(format!("player may add {} year(s)", k.player_option_years));
            }
            let mut x = row(vec![
                pcell(world, p.id),
                cell(c.expires.to_string()),
                cell(market::money(c.wage_weekly)),
                cell(c.release_clause.map(market::money).unwrap_or_else(|| "None".into())).tone(if c.release_clause.is_some() { "ok" } else { "" }),
                cell(if k.club_option_years > 0 { format!("{} year(s)", k.club_option_years) } else { "None".into() }),
                cell(extra.join("; ")),
            ]);
            if ok {
                if let Some(v) = c.release_clause {
                    x = x.act(
                        act("Buy out clause", "buy_out")
                            .arg("player", p.id)
                            .confirm(format!("Pay him {} to remove the release clause?", market::money(clause_cost(v)))),
                    );
                }
                if k.club_option_years == 0 {
                    x = x.act(
                        act("Add club option", "add_option").arg("player", p.id).confirm("Offer a 5% rise for the right to extend his contract by a year?"),
                    );
                } else if c.expires <= career.season.rollover {
                    x = x.act(
                        act("Use club option", "use_option")
                            .arg("player", p.id)
                            .confirm(format!("Extend his contract by {} year(s) on the same terms?", k.club_option_years)),
                    );
                }
            }
            x
        })
        .collect();
    // Deadline day.
    let mut deadline: Vec<Block> = Vec::new();
    match window {
        Some(close) => {
            let left = career.date.days_until(close);
            deadline.push(facts(
                "The window",
                vec![
                    fact("Shuts", close.to_string()),
                    fact("Days left", if left == 0 { "Today is deadline day".to_string() } else { left.to_string() }).tone(if left <= 1 { "bad" } else { "" }),
                ],
            ));
            let open = career
                .market
                .deals
                .iter()
                .filter(|x| x.open())
                .map(|x| {
                    let ours_in = x.to == club;
                    row(vec![
                        pcell(world, x.player_id),
                        cell(if ours_in { "Coming in" } else { "Going out" }),
                        if ours_in { x.from.map(|c| ccell(world, c)).unwrap_or_else(|| cell("Free agent")) } else { ccell(world, x.to) },
                        cell(market::money(x.offer.fee)),
                        cell(format!("{:?}", x.stage)),
                        cell(x.note.clone()),
                    ])
                })
                .collect();
            deadline.push(table("Deals still open", &["Player", "", "Club", "Fee on the table", "Stage", "Latest"], open, "No deals are open."));
            deadline.push(note(
                "A deal agreed by the end of deadline day goes through. Anything still being argued over when the window shuts waits for the next one.",
            ));
        }
        None => deadline.push(note(format!("The transfer window is shut. The next one opens on {}.", market::next_window_opens(career.date)))),
    }
    Page {
        title: "Deal room".into(),
        intro: "Transfer requests, offering players out, what the club is looking for, trials, contract clauses and deadline day.".into(),
        tabs: vec![
            tab("requests", "Transfer requests", vec![note("A player who is deeply unhappy, or who believes he has outgrown the club, may ask to leave."), table("Requests", &["Date", "Player", "Why", "Answer"], reqs, "Nobody has asked to leave.")]).badge(badge(career)),
            tab("offer", "Offer to clubs", vec![note("Offer a player round and up to three clubs he would suit, with the money, bid at once. He will know he was offered, and will not like it much."), table("Your players", &["Player", "Pos", "Age", "Asking price", "", "Last offered"], offer, "No players.")]),
            tab("wanted", "Wanted", wanted),
            tab("trials", "Trials", vec![note("A player without a club can train with the squad for two weeks. At the end the coaches say plainly how good he is, whatever your scouts knew before."), table("Trialists", &["Player", "From", "Until", "Report"], trials, "Nobody has been on trial."), table("Free agents near your level", &["Player", "Pos", "Age", "Nation"], free_rows, "No free agents near your level.")]),
            tab("clauses", "Contract clauses", vec![note("What is written into your players' contracts. A release clause can be bought out if the player is content; a club option lets you add a year later."), table("Contracts", &["Player", "Expires", "Wage", "Release clause", "Club option", "Other clauses"], clauses, "No contracts.")]),
            tab("deadline", "Deadline day", deadline),
        ],
        ..Default::default()
    }
}

pub fn run(world: &mut World, career: &mut Career, command: &str, args: &Value) -> Result<String, String> {
    match command {
        "offer" => offer_round(world, career, pages::arg_id(args, "player")?),
        "answer" => answer(world, career, pages::arg_id(args, "player")?, pages::arg_str(args, "how")?),
        "need" => {
            let pos = parse_pos(pages::arg_str(args, "position")?).ok_or("Unknown position.")?;
            add_need(career, pos, pages::arg_i64(args, "max_age")?.clamp(16, 40) as u8, pages::arg_i64(args, "max_fee")?)
        }
        "drop_need" => {
            if !can(career) {
                return Err("Not yours to change.".into());
            }
            let id = pages::arg_i64(args, "id")? as u32;
            career.extra.deals.needs.retain(|n| n.id != id);
            Ok("Removed from the wanted list.".into())
        }
        "shortlist" => {
            if !can(career) {
                return Err("Not yours to change.".into());
            }
            let id = pages::arg_id(args, "player")?;
            if !career.market.shortlist.contains(&id) {
                market::toggle_shortlist(world, career, id)?;
            }
            Ok("Added to your shortlist.".into())
        }
        "trial" => trial(world, career, pages::arg_id(args, "player")?),
        "buy_out" => buy_out(world, career, pages::arg_id(args, "player")?),
        "add_option" => add_option(world, career, pages::arg_id(args, "player")?),
        "use_option" => {
            if !can(career) {
                return Err("Whoever runs the club's contracts does this.".into());
            }
            super::contracts::use_option(world, career, pages::arg_id(args, "player")?)
        }
        _ => Err("Unknown deal room command.".into()),
    }
}
