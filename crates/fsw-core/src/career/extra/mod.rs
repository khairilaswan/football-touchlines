//! The newer club sections, each one a module with its own saved state, a
//! page (see `career::pages`) and its commands. `Extra` is the career's
//! field for all of them; the hooks below are called from the career loop.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::model::World;
use crate::pack::Pack;

use super::pages::{Page, PageInfo};
use super::Career;

pub mod analytics;
pub mod awards;
pub mod captaincy;
pub mod clubhouse;
pub mod conditions;
pub mod contracts;
pub mod deals;
pub mod develop;
pub mod discipline;
pub mod fairplay;
pub mod finance;
pub mod gala;
pub mod grapevine;
pub mod jobs;
pub mod loans;
pub mod matchday;
pub mod medical;
pub mod prep;
pub mod preseason;
pub mod referees;
pub mod registration;
pub mod speed_page;
pub mod staffroom;
pub mod tactics_plus;
pub mod vision;
pub mod worldhub;

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Extra {
    #[serde(default)]
    pub medical: medical::Medical,
    #[serde(default)]
    pub preseason: preseason::Preseason,
    #[serde(default)]
    pub jobs: jobs::Jobs,
    #[serde(default)]
    pub registration: registration::Registration,
    #[serde(default)]
    pub loans: loans::Loans,
    #[serde(default)]
    pub fairplay: fairplay::FairPlay,
    #[serde(default)]
    pub matchday: matchday::MatchDay,
    #[serde(default)]
    pub develop: develop::Develop,
    #[serde(default)]
    pub discipline: discipline::Discipline,
    #[serde(default)]
    pub staffroom: staffroom::StaffRoom,
    #[serde(default)]
    pub deals: deals::Deals,
    #[serde(default)]
    pub clubhouse: clubhouse::ClubHouse,
    #[serde(default)]
    pub analytics: analytics::Analytics,
    #[serde(default)]
    pub worldhub: worldhub::WorldHub,
    #[serde(default)]
    pub captaincy: captaincy::Captaincy,
    #[serde(default)]
    pub prep: prep::Prep,
    #[serde(default)]
    pub referees: referees::Referees,
    #[serde(default)]
    pub vision: vision::Vision,
    #[serde(default)]
    pub finance: finance::Finance,
    #[serde(default)]
    pub contracts: contracts::Contracts,
    #[serde(default)]
    pub awards: awards::Awards,
    #[serde(default)]
    pub tactics_plus: tactics_plus::TacticsPlus,
    /// What the manager did at recent final whistles (see `career::whistle`).
    #[serde(default)]
    pub whistle: crate::career::whistle::Book,
    /// The manager's touchline record: cards, fines, bans (see `career::confront`).
    #[serde(default)]
    pub touchline: crate::career::confront::Book,
}

/// Clears what belongs to the club the career has just left.
pub fn reset_club(career: &mut Career) {
    let e = &mut career.extra;
    e.medical = Default::default();
    e.analytics.month_start.clear();
    e.preseason = Default::default();
    e.loans = Default::default();
    e.fairplay.strikes = 0;
    e.fairplay.embargo_until = None;
    e.fairplay.warned = 0;
    e.finance.mine = Default::default();
    e.finance.past.clear();
    e.matchday = Default::default();
    e.develop = Default::default();
    e.deals = Default::default();
    e.prep = Default::default();
    e.staffroom.courses.retain(|c| c.staff.is_none());
    e.staffroom.retiring.clear();
    discipline::reset_club(career);
    captaincy::reset_club(career);
    registration::reset_club(career);
    clubhouse::reset(career);
    tactics_plus::reset_club(career);
    crate::career::dynamics::reset_club(career);
    crate::talk::life::reset_club(career);
    crate::career::kickfeed::reset_club(career);
}

fn info(key: &'static str, label: &'static str, group: &'static str, tip: &'static str, badge: usize) -> PageInfo {
    PageInfo { key, label, group, tip, badge: badge.min(99) as u32 }
}

/// The pages this seat can open, with their badges.
pub fn pages(world: &World, career: &Career) -> Vec<PageInfo> {
    let mut v = Vec::new();
    if !career.seat.at_club() {
        if matches!(career.seat.person, Some(super::roles::PersonSeat::Staff { job: super::roles::StaffJob::Coach, .. })) && !career.sacked {
            v.push(info("staffroom", "Staff development", "club", "Coaching courses and your own coaching badges.", 0));
        }
        return v;
    }
    let out = jobs::out_of_work(career);
    v.push(info("jobs", "Job centre", "office", "Vacancies at other clubs, your applications and your career so far.", jobs::badge(career)));
    if out {
        return v;
    }
    v.push(info(
        "grapevine",
        "Around the club",
        "office",
        "What your people do in their own time, where everyone is right now, who wants a word with you, and what they remember about you.",
        grapevine::badge(career),
    ));
    v.push(info(
        "medical",
        "Medical centre",
        "team",
        "Injuries by name, treatment, who is at risk and each player's injury history.",
        medical::badge(world, career),
    ));
    v.push(info(
        "registration",
        "Registration",
        "team",
        "The registered squad, homegrown and foreign-player rules, and work permits.",
        registration::badge(world, career),
    ));
    v.push(info(
        "captaincy",
        "Captaincy",
        "team",
        "Appoint the club captain, vice-captain and third captain, see the set-piece leaders, and pass messages to the squad through the captain.",
        captaincy::badge(world, career),
    ));
    v.push(info("develop", "Development", "team", "Preferred moves and individual player lessons.", 0));
    v.push(info("u21", "U21 / Reserves", "youth", "U21 / Reserves league table, recent results and senior player availability.", 0));
    v.push(info("u18", "U18 Squad", "youth", "U18 League table, results, player stats, scholarships and first pro contracts.", 0));
    v.push(info("youth_comps", "Youth Competitions", "youth", "National Youth Cup, Continental Youth League, youth international caps and honours.", 0));
    v.push(info("discipline", "Discipline", "team", "Incidents, fines and the code of conduct.", discipline::badge(career)));
    v.push(info("loans", "Loans", "team", "Your players at other clubs, recalls and who should go out next.", 0));
    v.push(info("matchday", "Match centre", "matches", "The next opponent, team talks, mind games and the cup draws.", matchday::badge(career)));
    v.push(info(
        "prep",
        "Match preparation",
        "matches",
        "Set-piece drills and opposition training in the days before the next match, the weather and pitch forecast, and who referees it.",
        prep::badge(career),
    ));
    v.push(info(
        "referees",
        "Referees",
        "matches",
        "Who referees your next match and what he is like (strict, lenient, lets the game flow), every referee's numbers this season, and your record under each one.",
        0,
    ));
    v.push(info(
        "analytics",
        "Season review",
        "analytics",
        "The team against its division, results by formation, the squad's season numbers, a two-player comparison, the squad planner and monthly awards.",
        0,
    ));
    v.push(info(
        "style",
        "Playing style",
        "team",
        "Your team's playing style as the board and fans see it, how famous it is becoming, staff who disagree about the tactics, and the managers who have worked out your plan.",
        tactics_plus::badge_style(career),
    ));
    v.push(info(
        "roles",
        "Roles and legends",
        "team",
        "Every role's numbers this season (a regista on progressive passes, a ball winner on tackles), the best player in each role in the league, coaches who specialise in teaching roles, legend roles named after retired players, and your own custom roles.",
        0,
    ));
    v.push(info("preseason", "Pre-season", "matches", "Friendlies and the training camp.", 0));
    v.push(info(
        "deals",
        "Deal room",
        "club",
        "Transfer requests, offering players out, the wanted list, trials, contract clauses and deadline day.",
        deals::badge(career),
    ));
    v.push(info("staffroom", "Staff development", "club", "Coaching courses, specialist reports, your badges and retirements.", 0));
    v.push(info(
        "clubhouse",
        "Club business",
        "club",
        "Projections, budgets, vision, supporters, affiliates, naming rights and ownership.",
        clubhouse::badge(career),
    ));
    v.push(info(
        "finances",
        "Finances",
        "club",
        "Income and spending, television money (equal share, live-match fees, merit), prize money, bank loans and debt, the credit rating and the financial rules.",
        0,
    ));
    v.push(info(
        "contracts",
        "Contracts",
        "club",
        "Every player's contract: wages, bonuses, release clauses, options and image rights; contract talks under way; contracts ending soon; agents' fees.",
        contracts::badge(career),
    ));
    v.push(info(
        "vision",
        "Club vision",
        "club",
        "The board's long-term plan (reach a division, win a trophy, clear the debts) and the owner's philosophy: play attacking football, sign young players, keep the wages down. How each aim and goal stands.",
        0,
    ));
    v.push(info("fairplay", "Financial rules", "club", "The league's spending rules and where the club stands.", fairplay::badge(world, career)));
    v.push(info(
        "awards",
        "World & League Awards",
        "world",
        "Ballon d'Or gala (Ballon d'Or, Kopa, Yashin, Gerd Müller, Johan Cruyff, Club of the Year & FIFPRO World XI), European Golden Shoe, continental & international tournament honours, live races, and your season review.",
        awards::badge(career),
    ));
    v.push(info(
        "international",
        "International",
        "world",
        "National teams: the international windows and your players' call-ups (ask a head coach to spare a player), the Euro Nations Series, Euro Crown and Globe Cup with qualifying, every national team's squad, coach and results, and the world ranking.",
        0,
    ));
    v.push(info("world", "World hub", "world", "Global Club Elo ranking, UEFA-style club & nation coefficients, international weeks, competition rules, search, glossary and holidays.", 0));
    v.push(info(
        "speed",
        "Game speed & detail level",
        "world",
        "Football Manager–style Match Detail Level (choose which leagues, cups, continental and international rounds run on the full 2D engine), world build-up detail, holiday fast-forward, cores in use, and seasonal archives.",
        0,
    ));
    v
}

pub fn view(world: &World, career: &Career, key: &str, args: &Value) -> Result<Page, String> {
    Ok(match key {
        "medical" => medical::page(world, career),
        "preseason" => preseason::page(world, career),
        "jobs" => jobs::page(world, career),
        "registration" => registration::page(world, career),
        "loans" => loans::page(world, career),
        "fairplay" => fairplay::page(world, career),
        "matchday" => matchday::page(world, career, args),
        "develop" | "u21" | "u18" | "youth_comps" => develop::page_for(world, career, key, args),
        "discipline" => discipline::page(world, career),
        "staffroom" => staffroom::page(world, career),
        "deals" => deals::page(world, career),
        "clubhouse" => clubhouse::page(world, career),
        "analytics" => analytics::page(world, career, args),
        "world" => worldhub::page(world, career, args),
        "international" => crate::career::intl::page::page(world, career, args),
        "speed" => speed_page::page(world, career, args),
        "grapevine" => grapevine::page(world, career, args),
        "captaincy" => captaincy::page(world, career),
        "prep" => prep::page(world, career),
        "vision" => vision::page(world, career),
        "finances" => finance::page(world, career),
        "contracts" => contracts::page(world, career),
        "awards" => awards::page(world, career, args),
        "referees" => referees::page_with(world, career, args),
        "style" | "roles" => tactics_plus::page(world, career, key, args)?,
        _ => return Err(format!("There is no page called {key}.")),
    })
}

pub fn act(world: &mut World, career: &mut Career, pack: &Pack, key: &str, command: &str, args: &Value) -> Result<String, String> {
    match key {
        "medical" => medical::run(world, career, command, args),
        "preseason" => preseason::run(world, career, command, args),
        "jobs" => jobs::run(world, career, pack, command, args),
        "registration" => registration::run(world, career, command, args),
        "loans" => loans::run(world, career, command, args),
        "fairplay" => fairplay::run(world, career, command, args),
        "matchday" => matchday::run(world, career, command, args),
        "develop" | "u21" | "u18" | "youth_comps" => develop::run(world, career, command, args),
        "discipline" => discipline::run(world, career, command, args),
        "staffroom" => staffroom::run(world, career, command, args),
        "deals" => deals::run(world, career, command, args),
        "clubhouse" => clubhouse::run(world, career, command, args),
        "world" => worldhub::run(world, career, pack, command, args),
        "international" => crate::career::intl::page::run(world, career, command, args),
        "speed" => speed_page::run(world, career, command, args),
        "grapevine" => grapevine::run(world, career, command, args),
        "captaincy" => captaincy::run(world, career, command, args),
        "prep" => prep::run(world, career, command, args),
        "vision" => vision::run(world, career, command, args),
        "finances" => finance::run(world, career, command, args),
        "contracts" => contracts::run(world, career, command, args),
        "awards" => awards::run(world, career, command, args),
        "referees" => referees::run(world, career, command, args),
        "style" | "roles" => tactics_plus::run(world, career, key, command, args),
        _ => Err(format!("There is no page called {key}.")),
    }
}

// ------------------------------------------------------------ hooks

/// Runs at the end of every day, before the date moves on.
pub fn daily(world: &mut World, career: &mut Career, pack: &Pack) {
    medical::sync(world, career);
    preseason::daily(world, career);
    jobs::daily(world, career);
    let _ = pack;
    registration::daily(world, career);
    matchday::daily(career);
    develop::daily(world, career);
    discipline::daily(world, career);
    staffroom::daily(world, career);
    deals::daily(world, career);
    contracts::daily(world, career);
    clubhouse::daily(world, career);
    worldhub::daily(world, career);
    awards::daily(world, career);
    captaincy::daily(world, career);
    prep::daily(world, career);
    vision::daily(world, career);
    tactics_plus::daily(world, career);
    if career.date.day == 1 {
        loans::monthly(world, career);
        fairplay::monthly(world, career);
        contracts::monthly(world, career);
        registration::monthly_residency(world, career);
    }
}

/// Runs once the new season's fixtures exist and ledgers have been reset.
pub fn new_season(world: &mut World, career: &mut Career) {
    career.extra.preseason.camp = None;
    career.extra.registration.ai_synced_day = None;
    clubhouse::new_season(world, career);
    vision::new_season(world, career);
}

/// Runs on the last day of a season, once final prizes and sponsor bonuses are
/// booked and before the books are closed.
pub fn season_end(world: &mut World, career: &mut Career) {
    crate::talk::memory::fold(world, career);
    finance::season_end(world, career);
    fairplay::season_end(world, career);
    finance::check_insolvency(world, career);
    finance::corporation_tax(world, career);
    clubhouse::season_end(world, career);
    vision::season_end(world, career);
    staffroom::season_end(world, career);
    deals::season_end(career);
    analytics::season_end(world, career);
    tactics_plus::season_end(world, career);
}

/// Runs when the career club's competitive match has been applied.
pub fn after_match(world: &mut World, career: &mut Career, fixture: &super::Fixture, outcome: &crate::matchsim::MatchOutcome) {
    let side = u8::from(fixture.away == career.club_id);
    let reds: Vec<crate::model::Id> = outcome.players.iter().filter(|l| l.team == side && l.red && l.yellow < 2).map(|l| l.id).collect();
    for id in reds {
        discipline::sent_off(world, career, id);
    }
    matchday::after_match(world, career, fixture);
    prep::after_match(world, career, fixture, outcome);
    clubhouse::after_match(world, career, fixture, outcome);
}
