//! The club side: the summer programme and training camp, facility upkeep,
//! community work, the club's media and the monthly report to the owner.

use crate::career::kickfeed::{self, Author, Draft, PostKind, Tone};
use crate::career::{extra, facilities, market, Career};
use crate::model::World;

use super::{delegated, holder, holder_name, log, profile, Action, Duty, Job};

crate::knobs! {
    KNOBS in "duties.club", group "club", section "Delegation: club and business";
    /// Supporters' sentiment gained from a community event (-100 to 100 scale).
    pub COMMUNITY_SENTIMENT: i32 = 3;
    /// Supporters' confidence gained from a community event.
    pub COMMUNITY_CONFIDENCE: i32 = 1;
    /// Sentiment lost when a community event goes wrong.
    pub COMMUNITY_FLOP: i32 = -2;
}

pub(crate) fn daily(world: &mut World, career: &mut Career) {
    let today = career.date;
    if career.seat.manager && delegated(career, Duty::Friendlies) && today.weekday() == 1 {
        camp(world, career);
    }
    if career.seat.owner && today.weekday() == 3 && delegated(career, Duty::FacilityUpkeep) {
        upkeep(world, career);
    }
    if career.seat.owner && today.day == 10 && delegated(career, Duty::Community) {
        community(world, career);
    }
    if career.seat.manager && delegated(career, Duty::Media) {
        media(world, career);
    }
    if career.seat.owner && today.day == 1 && delegated(career, Duty::BoardReports) {
        board_report(world, career);
    }
}

fn camp(world: &mut World, career: &mut Career) {
    if !profile::on(career, Duty::Friendlies, "camp") {
        return;
    }
    let year = career.season.year;
    if career.extra.preseason.camp.as_ref().is_some_and(|c| c.year == year) || career.duties.done.contains(&format!("camp-{year}")) {
        return;
    }
    let Some(start) = extra::preseason::league_start(career) else { return };
    let days = career.date.days_until(start);
    if !(10..=40).contains(&days) {
        return;
    }
    career.duties.done.insert(format!("camp-{year}"));
    let limit = profile::spend(world, career, Duty::Friendlies).unwrap_or(0);
    // The best camp within the limit.
    let pick = (0..extra::preseason::CAMPS.len()).rev().find(|k| extra::preseason::camp_cost(world, career, *k) <= limit).unwrap_or(0);
    let cost = extra::preseason::camp_cost(world, career, pick);
    let place = extra::preseason::CAMPS[pick].0;
    let job = Job::new(
        Duty::Friendlies,
        format!("Book a week at {place}"),
        format!(
            "A pre-season training camp at {place}{} brings the squad together before the season.",
            if cost > 0 { format!(" for {}", market::money(cost)) } else { String::new() }
        ),
        Action::Camp { option: pick },
    )
    .cost(cost);
    super::act_job(world, career, job);
}

fn upkeep(world: &mut World, career: &mut Career) {
    facilities::ensure(world, career);
    let line = profile::opt(career, Duty::FacilityUpkeep, "repair_below") as f32;
    let limit = profile::spend(world, career, Duty::FacilityUpkeep).unwrap_or(0);
    let worst = career
        .facilities
        .items
        .values()
        .filter(|f| f.level > 0 && f.condition < line)
        .min_by(|a, b| a.condition.total_cmp(&b.condition))
        .map(|f| (f.kind, f.condition));
    let Some((kind, cond)) = worst else { return };
    let cost = facilities::repair_cost(world, career, kind);
    if cost <= 0 {
        return;
    }
    let job = Job::new(
        Duty::FacilityUpkeep,
        format!("Repair the {}", kind.name().to_lowercase()),
        format!("The {} is at {:.0}% condition. Putting it right costs {}.", kind.name().to_lowercase(), cond, market::money(cost)),
        Action::Repair { facility: kind, cost },
    )
    .cost(cost)
    .slip(
        Action::Repair { facility: kind, cost },
        format!("agreed the {} repair without getting other quotes, and paid over the odds.", kind.name().to_lowercase()),
        cost / 3,
    );
    if cost > limit {
        // Over the limit: always asked, whatever the mode.
    }
    super::act_job(world, career, job);
}

const IDEAS: [&str; 6] = [
    "a coaching clinic at local schools",
    "a hospital visit by the players",
    "a charity match for a local cause",
    "free tickets for youth clubs",
    "a food-bank collection at the ground",
    "a walking-football session for older fans",
];

fn community(world: &mut World, career: &mut Career) {
    let limit = profile::spend(world, career, Duty::Community).unwrap_or(0);
    let cost = profile::default_spend(world, career, Duty::Community).unwrap_or(0).min(limit.max(0));
    let idea = IDEAS[(career.date.month as usize + career.season.year as usize) % IDEAS.len()];
    let job = Job::new(
        Duty::Community,
        format!("Community work: {idea}"),
        format!("This month: {idea}, for about {}.", market::money(cost)),
        Action::Community { cost, idea: idea.into() },
    )
    .cost(cost)
    .slip(
        Action::Community { cost, idea: format!("{idea} (badly organised)") },
        format!("organised {idea}, but it was badly run and drew some bad press."),
        cost,
    );
    super::act_job(world, career, job);
}

pub(crate) fn community_event(world: &mut World, career: &mut Career, cost: i64, idea: &str) -> Result<String, String> {
    let club = career.club_id;
    let flop = idea.contains("badly organised");
    {
        let c = world.clubs.iter_mut().find(|c| c.id == club).ok_or("no club")?;
        if c.finances.balance < cost {
            return Err(format!("the club cannot afford {}", market::money(cost)));
        }
        c.finances.balance -= cost;
        let f = &mut c.record.supporters.culture;
        let s = if flop { COMMUNITY_FLOP() } else { COMMUNITY_SENTIMENT() };
        f.sentiment = (i32::from(f.sentiment) + s).clamp(-100, 100) as i8;
        if !flop {
            f.confidence = (i32::from(f.confidence) + COMMUNITY_CONFIDENCE()).clamp(1, 99) as u8;
        }
    }
    if let Some(cs) = career.clubs.get_mut(&club) {
        cs.ledger.fees_and_bonuses += cost;
    }
    let text = if flop {
        format!("Our {} did not go to plan. We will do better.", idea.replace(" (badly organised)", ""))
    } else {
        format!("Proud of the squad today: {idea}. Thank you to everyone who came along!")
    };
    kickfeed::publish(world, career, Draft::new(Author::Club(club), PostKind::Charity, if flop { Tone::Sad } else { Tone::Proud }, text, 4));
    Ok(if flop { "It went badly; the fans noticed.".into() } else { format!("{} The fans appreciated it.", capital(idea)) })
}

fn capital(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
        None => String::new(),
    }
}

fn media(world: &mut World, career: &mut Career) {
    let club = career.club_id;
    let today = career.date;
    let h = holder(career, Duty::Media);
    let who = holder_name(world, career, h);
    // A preview the day before each match.
    if profile::on(career, Duty::Media, "posts") {
        let next = career.next_fixture().cloned().filter(|f| today.days_until(f.date) == 1);
        if let Some(f) = next {
            let key = format!("preview-{}", f.id);
            if !career.duties.done.contains(&key) {
                career.duties.done.insert(key);
                let opp = world.club(if f.home == club { f.away } else { f.home }).map(|c| c.name.clone()).unwrap_or_default();
                let text = format!(
                    "Matchday tomorrow: {} against {opp}. {} See you there!",
                    f.round_name,
                    if f.home == club { "Back at home." } else { "Our travelling fans, we need you." }
                );
                let job = Job::new(Duty::Media, format!("Post a preview of the {opp} game"), text.clone(), Action::Post { text });
                if super::mode(career, Duty::Media) == super::Mode::Suggest || super::mode(career, Duty::Media) == super::Mode::Ask {
                    super::act_job(world, career, job);
                } else {
                    let _ = post(world, career, &job.detail);
                    log(career, Duty::Media, &who, format!("Posted a preview of the {opp} game on the club account."));
                }
            }
        }
    }
    // Rumours about our players doing the rounds.
    if profile::on(career, Duty::Media, "rumours") && today.weekday() == 4 {
        let ours: Vec<crate::model::Id> = world.squad(club).map(|p| p.id).collect();
        let rumours: Vec<(u32, String)> = career
            .kickfeed
            .posts
            .iter()
            .filter(|p| matches!(p.kind, PostKind::Rumour | PostKind::Leak) && p.d.days_until(today) <= 7)
            .filter(|p| p.tags.iter().any(|t| matches!(t, Author::Player(id) if ours.contains(id))))
            .map(|p| (p.id, p.text.clone()))
            .collect();
        let fresh: Vec<(u32, String)> = rumours.into_iter().filter(|(id, _)| !career.duties.done.contains(&format!("rumour-{id}"))).take(3).collect();
        if !fresh.is_empty() {
            for (id, _) in &fresh {
                career.duties.done.insert(format!("rumour-{id}"));
            }
            let list: Vec<String> = fresh.iter().map(|(_, t)| format!("\u{2022} {t}")).collect();
            career.message(
                &who,
                "Rumours going round",
                format!(
                    "A heads-up on what is being said about our players:\n{}\n\nSay nothing, or deal with it in your next press conference.",
                    list.join("\n")
                ),
            );
            log(career, Duty::Media, &who, format!("Warned you about {} rumours.", fresh.len()));
        }
    }
}

pub(crate) fn post(world: &World, career: &mut Career, text: &str) -> Result<String, String> {
    let club = career.club_id;
    kickfeed::publish(world, career, Draft::new(Author::Club(club), PostKind::Matchday, Tone::Happy, text, 3));
    Ok("Posted on the club account.".into())
}

fn board_report(world: &mut World, career: &mut Career) {
    let club = career.club_id;
    let Some(c) = world.club(club) else { return };
    let who = holder_name(world, career, holder(career, Duty::BoardReports));
    let (wages, _) = market::weekly_wages(world, club);
    let budget = c.finances.wage_budget_weekly;
    let mut lines = vec![format!("Bank balance {}. Transfer budget {}.", market::money(c.finances.balance), market::money(c.finances.transfer_budget))];
    lines.push(format!(
        "Wages {} a week against a budget of {}{}.",
        market::money(wages),
        market::money(budget),
        if wages > budget { " (over budget)" } else { "" }
    ));
    if let Some((&comp, _)) = career.season.leagues.iter().find(|(id, _)| career.table(**id).iter().any(|r| r.club_id == club)) {
        let table = career.table(comp);
        if let Some(pos) = table.iter().position(|r| r.club_id == club) {
            let expected = career.clubs.get(&club).map(|c| c.expected_position).unwrap_or(0);
            lines.push(format!(
                "League: {} of {} after {} games{}.",
                crate::career::ordinal(pos as u8 + 1),
                table.len(),
                table[pos].played,
                if expected > 0 { format!(" (the target is {})", crate::career::ordinal(expected)) } else { String::new() }
            ));
        }
    }
    let f = &c.record.supporters.culture;
    lines.push(format!(
        "Supporters: confidence {} out of 100, mood {}.",
        f.confidence,
        if f.sentiment >= 20 {
            "good"
        } else if f.sentiment <= -20 {
            "poor"
        } else {
            "mixed"
        }
    ));
    let n = career.duties.log.iter().filter(|l| l.date.days_until(career.date) <= 31).count();
    if n > 0 {
        lines.push(format!(
            "Staff acted for you {n} times this month; mistakes: {}.",
            career.duties.mistakes.iter().filter(|m| m.date.days_until(career.date) <= 31).count()
        ));
    }
    let month = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"]
        [usize::from(career.date.month.saturating_sub(1)).min(11)];
    career.message(&who, &format!("Monthly report: {month}"), lines.join("\n"));
    log(career, Duty::BoardReports, &who, format!("Sent the {month} report."));
}
