//! The wider world: international breaks and the nations' ranking, the
//! rules of each competition, a search across the game, a glossary, and
//! going on holiday.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::career::pages::{self, act, actions, ccell, cell, fact, facts, note, number, pcell, row, select, tab, table, text_input, Block, Page};
use crate::career::{self, market, Career, FixtureKind, Stop};
use crate::date::Date;
use crate::model::{CompetitionKind, Id, World};
use crate::pack::Pack;
use crate::rng::{hash_str, Rng};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct IntlMatch {
    pub date: Date,
    pub home: String,
    pub away: String,
    pub home_goals: u8,
    pub away_goals: u8,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct WorldHub {
    /// The breaks already played, by their Wednesday.
    #[serde(default)]
    pub breaks: Vec<Date>,
    /// Ranking points by nation code.
    #[serde(default)]
    pub ranking: BTreeMap<String, f32>,
    #[serde(default)]
    pub results: Vec<IntlMatch>,
    /// The career club's players in the latest squads.
    #[serde(default)]
    pub called: Vec<Id>,
    /// Holiday: come back early when a bid arrives, a player is hurt, or an urgent decision arrives.
    #[serde(default)]
    pub stop_on_bid: bool,
    #[serde(default)]
    pub stop_on_injury: bool,
    #[serde(default = "default_true")]
    pub stop_on_urgent: bool,
    #[serde(default = "default_true")]
    pub use_current_tactic: bool,
    /// "leave", "reject_all", or "accept_listed"
    #[serde(default)]
    pub offer_policy: String,
}

fn default_true() -> bool {
    true
}

/// The four international weeks: the Wednesday on or after these dates.
fn break_days(season: i32) -> [Date; 4] {
    [Date::new(season, 9, 6), Date::new(season, 10, 11), Date::new(season, 11, 15), Date::new(season + 1, 3, 22)].map(|d| d.next_weekday(2))
}

pub fn next_break(career: &Career) -> Option<Date> {
    break_days(career.season.year).into_iter().find(|d| *d >= career.date)
}

fn strength(world: &World, code: &str) -> Option<(f32, Vec<Id>)> {
    let mut v: Vec<(u8, Id)> = world.players.iter().filter(|p| p.person.nationality == code).map(|p| (p.ability, p.id)).collect();
    if v.len() < 16 {
        return None;
    }
    v.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    v.truncate(23);
    let avg = v.iter().take(14).map(|x| f32::from(x.0)).sum::<f32>() / 14.0;
    Some((avg, v.into_iter().map(|x| x.1).collect()))
}

/// One international week: squads are named, each nation plays once, the
/// players who appear win a cap and come back a little tired.
fn play_break(world: &mut World, career: &mut Career) {
    let today = career.date;
    let mut rng = Rng::new(career.seed ^ hash_str(&format!("internationals-{today}")));
    let mut nations: Vec<(String, f32, Vec<Id>)> =
        world.nations.iter().filter_map(|n| strength(world, &n.code).map(|(s, ids)| (n.code.clone(), s, ids))).collect();
    if nations.len() < 2 {
        return;
    }
    // Pair them off at random.
    for i in (1..nations.len()).rev() {
        let j = rng.range_u32(0, i as u32) as usize;
        nations.swap(i, j);
    }
    let club = career.club_id;
    let mut called = Vec::new();
    let mut hurt = Vec::new();
    for pair in nations.chunks(2) {
        let [a, b] = pair else { continue };
        let edge = (a.1 - b.1) / 10.0 + 0.15;
        let goals = |rng: &mut Rng, mean: f32| (0..8).filter(|_| rng.chance(f64::from((mean / 8.0).clamp(0.02, 0.6)))).count() as u8;
        let (ga, gb) = (goals(&mut rng, 1.35 + edge), goals(&mut rng, 1.35 - edge));
        // Ranking: a win over a stronger side is worth more.
        let (ra, rb) =
            (career.extra.worldhub.ranking.get(&a.0).copied().unwrap_or(a.1 * 10.0), career.extra.worldhub.ranking.get(&b.0).copied().unwrap_or(b.1 * 10.0));
        let expected = 1.0 / (1.0 + 10f32.powf((rb - ra) / 200.0));
        let actual = match ga.cmp(&gb) {
            std::cmp::Ordering::Greater => 1.0,
            std::cmp::Ordering::Equal => 0.5,
            std::cmp::Ordering::Less => 0.0,
        };
        let d = 20.0 * (actual - expected);
        career.extra.worldhub.ranking.insert(a.0.clone(), ra + d);
        career.extra.worldhub.ranking.insert(b.0.clone(), rb - d);
        career.extra.worldhub.results.push(IntlMatch { date: today, home: a.0.clone(), away: b.0.clone(), home_goals: ga, away_goals: gb });
        for (side, scored) in [(a, ga), (b, gb)] {
            // Fourteen of the twenty-three get on the pitch.
            let mut scorers = scored;
            for (k, id) in side.2.iter().enumerate() {
                let plays = k < 11 || (k < 17 && rng.chance(0.5));
                if side.2.len() > k && world.player(*id).is_some_and(|p| p.club_id == Some(club)) {
                    called.push(*id);
                }
                if !plays {
                    continue;
                }
                if let Some(p) = world.players.iter_mut().find(|p| p.id == *id) {
                    p.caps = p.caps.saturating_add(1);
                    if scorers > 0 && !matches!(p.position, crate::model::Position::GK) && rng.chance(0.25) {
                        p.record.international_goals = p.record.international_goals.saturating_add(1);
                        scorers -= 1;
                    }
                }
                let s = career.players.entry(*id).or_default();
                s.condition = (s.condition - 0.08).max(0.5);
                if s.injury_days == 0 && rng.chance(0.012) {
                    s.injury_days = rng.range_u32(5, 16) as u16;
                    hurt.push(*id);
                }
            }
        }
    }
    let n = career.extra.worldhub.results.len();
    if n > 120 {
        career.extra.worldhub.results.drain(0..n - 120);
    }
    career.extra.worldhub.called = called.clone();
    if career.seat.at_club() && !called.is_empty() {
        let names: Vec<String> = called
            .iter()
            .filter_map(|id| world.player(*id))
            .map(|p| format!("{} ({})", p.person.full_name(), world.nation_name(&p.person.nationality)))
            .collect();
        let back: Vec<String> = hurt.iter().filter(|id| called.contains(id)).filter_map(|id| world.player(*id)).map(|p| p.person.full_name()).collect();
        let tail = if back.is_empty() { String::new() } else { format!(" Back injured: {}.", back.join(", ")) };
        career.message(
            "Club secretary",
            "International week",
            format!("Away with their countries this week: {}. Those who played come back a little tired.{tail}", names.join(", ")),
        );
    }
    super::medical::sync(world, career);
}

pub fn daily(world: &mut World, career: &mut Career) {
    let today = career.date;
    // The old international weeks, before national teams played for real.
    if career.intl.ready {
        return;
    }
    if break_days(career.season.year).contains(&today) && !career.extra.worldhub.breaks.contains(&today) {
        career.extra.worldhub.breaks.push(today);
        if career.extra.worldhub.breaks.len() > 12 {
            career.extra.worldhub.breaks.remove(0);
        }
        play_break(world, career);
    }
}

// ------------------------------------------------------------ holiday

/// Lets the assistant run things for up to `days`: matches are played with
/// the usual team selection and the days go by until something stops them.
pub fn holiday(world: &mut World, career: &mut Career, pack: &Pack, days: i64) -> Result<String, String> {
    if career.sacked {
        return Err("There is no club to leave in anyone's hands.".into());
    }
    let days = days.clamp(1, 90);
    let until = career.date.add_days(days);
    let club = career.club_id;
    let bids_before = career.market.deals.iter().filter(|d| d.open() && d.from == Some(club)).count();
    let hurt_before: Vec<Id> = world.squad(club).filter(|p| career.players.get(&p.id).is_some_and(|s| s.injury_days >= 14)).map(|p| p.id).collect();
    let (stop_bid, stop_injury) = (career.extra.worldhub.stop_on_bid, career.extra.worldhub.stop_on_injury);
    let mut played = 0;
    let mut why = "You are back.".to_string();
    let was = career.speed.skipping;
    career.speed.skipping = true;
    let out = away(world, career, pack, until, bids_before, &hurt_before, (stop_bid, stop_injury), &mut played, &mut why);
    career.speed.skipping = was;
    out?;
    Ok(format!("{why} It is {}. The team played {played} match{} while you were away.", career.date, if played == 1 { "" } else { "es" }))
}

/// The days away (fast-forward is on meanwhile; see `career::speed`).
#[allow(clippy::too_many_arguments)]
fn away(
    world: &mut World,
    career: &mut Career,
    pack: &Pack,
    until: Date,
    bids_before: usize,
    hurt_before: &[Id],
    (stop_bid, stop_injury): (bool, bool),
    played: &mut u32,
    why: &mut String,
) -> Result<(), String> {
    let club = career.club_id;
    for _ in 0..400 {
        if career.date >= until {
            break;
        }
        match career::advance_day(world, career, pack) {
            Stop::MatchDay { .. } => {
                career::play_match(world, career, pack, false)?;
                *played += 1;
            }
            Stop::IntlMatchDay { .. } => {
                career::intl::job::play_match(world, career, false)?;
            }
            Stop::SeasonEnd { .. } => {
                *why = "The season has ended, so you are called back.".into();
                break;
            }
            Stop::Sacked => {
                *why = "The board has called you back with bad news.".into();
                break;
            }
            Stop::Week { .. } => {}
        }
        if stop_bid && career.market.deals.iter().filter(|d| d.open() && d.from == Some(club)).count() > bids_before {
            *why = "A club has bid for one of your players, so you are called back.".into();
            break;
        }
        if stop_injury && world.squad(club).any(|p| !hurt_before.contains(&p.id) && career.players.get(&p.id).is_some_and(|s| s.injury_days >= 14)) {
            *why = "A player has picked up a serious injury, so you are called back.".into();
            break;
        }
    }
    Ok(())
}

/// Holiday until a specific return date ("YYYY-MM-DD").
pub fn holiday_until(world: &mut World, career: &mut Career, pack: &Pack, date_str: &str) -> Result<String, String> {
    let target = Date::parse(date_str).ok_or("Pick a valid return date (YYYY-MM-DD).")?;
    let days = career.date.days_until(target);
    if days <= 0 {
        return Err("Return date must be after today.".into());
    }
    holiday(world, career, pack, days.min(180))
}

/// Result of advancing a single day during an interactive (interruptible) vacation.
#[derive(Debug, Clone, Serialize)]
pub struct HolidayStep {
    pub date: Date,
    pub done: bool,
    pub played_today: bool,
    pub match_summary: Option<String>,
    pub reason: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct HolidayOptions {
    #[serde(default)]
    pub stop_on_bid: Option<bool>,
    #[serde(default)]
    pub stop_on_injury: Option<bool>,
    #[serde(default)]
    pub stop_on_urgent: Option<bool>,
    #[serde(default)]
    pub use_current_tactic: Option<bool>,
    /// "leave", "reject_all", or "accept_listed"
    #[serde(default)]
    pub offer_policy: Option<String>,
}

/// Advances one day of a holiday so the UI can show live progress and let the
/// player click "Return immediately" at any moment.
pub fn holiday_step(world: &mut World, career: &mut Career, pack: &Pack, until: Date, opts: Option<HolidayOptions>) -> Result<HolidayStep, String> {
    if career.sacked {
        return Err("There is no club to leave in anyone's hands.".into());
    }
    if let Some(o) = opts {
        if let Some(v) = o.stop_on_bid {
            career.extra.worldhub.stop_on_bid = v;
        }
        if let Some(v) = o.stop_on_injury {
            career.extra.worldhub.stop_on_injury = v;
        }
        if let Some(v) = o.stop_on_urgent {
            career.extra.worldhub.stop_on_urgent = v;
        }
        if let Some(v) = o.use_current_tactic {
            career.extra.worldhub.use_current_tactic = v;
        }
        if let Some(v) = o.offer_policy {
            career.extra.worldhub.offer_policy = v;
        }
    }
    if career.date >= until {
        return Ok(HolidayStep { date: career.date, done: true, played_today: false, match_summary: None, reason: Some("You are back.".into()) });
    }
    let club = career.club_id;
    let bids_before = career.market.deals.iter().filter(|d| d.open() && d.from == Some(club)).count();
    let urgent_before = career.inbox.iter().filter(|m| !m.read && m.flagged).count()
        + career.facilities.situations.len();
    let hurt_before: Vec<Id> = world.squad(club).filter(|p| career.players.get(&p.id).is_some_and(|s| s.injury_days >= 14)).map(|p| p.id).collect();
    let stop_bid = career.extra.worldhub.stop_on_bid;
    let stop_injury = career.extra.worldhub.stop_on_injury;
    let stop_urgent = career.extra.worldhub.stop_on_urgent;
    let offer_policy = career.extra.worldhub.offer_policy.clone();

    let was = career.speed.skipping;
    let prev_auto = career.clubs.get(&club).map(|cs| cs.tactic.auto_select).unwrap_or(true);
    if !career.extra.worldhub.use_current_tactic {
        if let Some(cs) = career.clubs.get_mut(&club) {
            cs.tactic.auto_select = true;
        }
    }
    career.speed.skipping = true;
    let mut played_today = false;
    let mut match_summary = None;
    let mut reason = None;
    let mut done = false;
    let step_res = career::advance_day(world, career, pack);
    match step_res {
        Stop::MatchDay { .. } => {
            let res = career::play_match(world, career, pack, false);
            career.speed.skipping = was;
            if let Some(cs) = career.clubs.get_mut(&club) {
                cs.tactic.auto_select = prev_auto;
            }
            let pm = res?;
            played_today = true;
            let h = world.club(pm.fixture.home).map(|c| c.short_name.as_str()).unwrap_or("Home");
            let a = world.club(pm.fixture.away).map(|c| c.short_name.as_str()).unwrap_or("Away");
            match_summary = Some(format!("{h} {}-{} {a}", pm.outcome.home_goals, pm.outcome.away_goals));
        }
        Stop::IntlMatchDay { .. } => {
            let res = career::intl::job::play_match(world, career, false);
            career.speed.skipping = was;
            if let Some(cs) = career.clubs.get_mut(&club) {
                cs.tactic.auto_select = prev_auto;
            }
            let pm = res?;
            played_today = true;
            match_summary = Some(format!("{} {}-{} {}", pm.home.name, pm.outcome.home_goals, pm.outcome.away_goals, pm.away.name));
        }
        Stop::SeasonEnd { .. } => {
            career.speed.skipping = was;
            if let Some(cs) = career.clubs.get_mut(&club) {
                cs.tactic.auto_select = prev_auto;
            }
            done = true;
            reason = Some("The season has ended, so you are called back.".into());
        }
        Stop::Sacked => {
            career.speed.skipping = was;
            if let Some(cs) = career.clubs.get_mut(&club) {
                cs.tactic.auto_select = prev_auto;
            }
            done = true;
            reason = Some("The board has called you back with bad news.".into());
        }
        Stop::Week { .. } => {
            career.speed.skipping = was;
            if let Some(cs) = career.clubs.get_mut(&club) {
                cs.tactic.auto_select = prev_auto;
            }
        }
    }

    // Apply holiday transfer offer policy if configured.
    if offer_policy == "reject_all" || offer_policy == "accept_listed" {
        let incoming: Vec<(u32, Id, i64)> = career
            .market
            .deals
            .iter()
            .filter(|d| d.open() && d.from == Some(club) && d.stage == market::Stage::AwaitingUser)
            .map(|d| (d.id, d.player_id, d.offer.fee))
            .collect();
        for (deal_id, pid, fee) in incoming {
            if offer_policy == "reject_all" {
                let _ = market::answer_bid(world, career, deal_id, market::Answer::Reject, None);
            } else if offer_policy == "accept_listed" {
                let listed = career.market.listed.contains(&pid);
                let ask = world.player(pid).map(|p| market::asking_price(world, career, p)).unwrap_or(i64::MAX);
                if listed && fee >= ask {
                    let _ = market::answer_bid(world, career, deal_id, market::Answer::Accept, None);
                } else {
                    let _ = market::answer_bid(world, career, deal_id, market::Answer::Reject, None);
                }
            }
        }
    }

    if !done && stop_bid && career.market.deals.iter().filter(|d| d.open() && d.from == Some(club)).count() > bids_before {
        done = true;
        reason = Some("A club has bid for one of your players, so you are called back.".into());
    }
    if !done && stop_injury && world.squad(club).any(|p| !hurt_before.contains(&p.id) && career.players.get(&p.id).is_some_and(|s| s.injury_days >= 14)) {
        done = true;
        reason = Some("A player has picked up a serious injury, so you are called back.".into());
    }
    let urgent_after = career.inbox.iter().filter(|m| !m.read && m.flagged).count()
        + career.facilities.situations.len();
    if !done && stop_urgent && urgent_after > urgent_before {
        done = true;
        reason = Some("An urgent decision arrived while you were away, so you are called back.".into());
    }
    if !done && career.date >= until {
        done = true;
        reason = Some("You are back.".into());
    }
    Ok(HolidayStep { date: career.date, done, played_today, match_summary, reason })
}

// ------------------------------------------------------------ page

fn international_tab(world: &World, career: &Career) -> Vec<Block> {
    if career.intl.ready {
        return vec![
            note("National teams now play real fixtures: the Euro Nations Series, the Euro Crown and the Globe Cup with their qualifying, and friendlies. Their squads, results, tables and the world ranking are on the International page (World menu)."),
            actions("", vec![act("Open International", "go").arg("page", "international").primary()]),
        ];
    }
    let h = &career.extra.worldhub;
    let mut out = vec![facts(
        "International weeks",
        vec![
            fact("Next", next_break(career).map(|d| d.to_string()).unwrap_or_else(|| "None left this season".into())),
            fact("Played this season", h.breaks.iter().filter(|d| **d >= Date::new(career.season.year, 7, 1)).count().to_string()),
        ],
    )];
    out.push(note("Four times a season the best players of each nation go away for a match. Those who play win a cap and come back a little tired; now and then one comes back hurt. Club fixtures are not moved."));
    let called = h
        .called
        .iter()
        .filter_map(|id| world.player(*id))
        .filter(|p| p.club_id == Some(career.club_id))
        .map(|p| {
            row(vec![
                pcell(world, p.id),
                cell(world.nation_name(&p.person.nationality)),
                cell(p.caps.to_string()),
                cell(p.record.international_goals.to_string()),
            ])
        })
        .collect();
    out.push(table("Your players in the last squads", &["Player", "Nation", "Caps", "Goals"], called, "None of your players were called up."));
    let mut rank: Vec<(&String, &f32)> = h.ranking.iter().collect();
    rank.sort_by(|a, b| b.1.total_cmp(a.1));
    let rows = rank
        .iter()
        .enumerate()
        .take(30)
        .map(|(i, (code, pts))| row(vec![cell((i + 1).to_string()), cell(world.nation_name(code)), cell(format!("{pts:.0}"))]))
        .collect();
    out.push(table("Nations ranking", &["", "Nation", "Points"], rows, "The ranking starts with the first international week."));
    let last = h
        .results
        .iter()
        .rev()
        .take(16)
        .map(|m| {
            row(vec![
                cell(m.date.to_string()),
                cell(world.nation_name(&m.home)),
                cell(format!("{}-{}", m.home_goals, m.away_goals)),
                cell(world.nation_name(&m.away)),
            ])
        })
        .collect();
    out.push(table("Latest results", &["Date", "", "", ""], last, "No internationals have been played."));
    out
}

/// The football nations of the world: their ranking by coefficient (which
/// decides the continental places), FM-style nation facts and leagues.
fn nations_tab(world: &World, args: &Value) -> Vec<Block> {
    let leagues = world.league_nations();
    let mut ranked: Vec<&crate::model::Nation> = world.nations.iter().filter(|n| leagues.contains(&n.code)).collect();
    ranked.sort_by(|a, b| b.record.profile.coefficient.total_cmp(&a.record.profile.coefficient).then(a.name.cmp(&b.name)));
    let pick = args.get("nation").and_then(|v| v.as_str()).unwrap_or("");
    let options: Vec<(String, String)> = ranked.iter().map(|n| (n.code.clone(), n.name.clone())).collect();
    let mut out = vec![
        note("Every nation with leagues in this world, ranked by its coefficient: the points its clubs earned in the continental cups over five seasons. The higher the rank, the more clubs it sends to the continental cups. Open a nation for its facts, its leagues and its biggest clubs."),
        actions("", vec![act("Open", "show").input(select("nation", "Nation", options, pick)).primary()]),
    ];
    let top_division = |code: &str| world.competitions.iter().find(|c| c.nation == code && c.kind == CompetitionKind::League && c.tier == Some(1));
    if let Some(n) = ranked.iter().find(|n| n.code == pick) {
        let r = &n.record;
        let p = &r.profile;
        let rank = ranked.iter().position(|x| x.code == n.code).map(|i| i + 1).unwrap_or(0);
        let rating = |v: u8| if v == 0 { "Unknown".to_string() } else { format!("{v} / 100") };
        let mut rows = vec![
            fact("Association", r.association.clone()),
            fact("Nickname", if p.nickname.is_empty() { "None".to_string() } else { p.nickname.clone() }),
            fact("Region", if p.region.is_empty() { r.continent.clone() } else { p.region.clone() }),
            fact("Capital", p.capital.clone()),
            fact("Population", if p.population_m > 0.0 { format!("{:.1} million", p.population_m) } else { "Unknown".into() }),
            fact("Currency", p.currency.clone()),
            fact(
                "National stadium",
                if p.national_stadium.is_empty() { world.meta.national_stadiums.get(&n.code).cloned().unwrap_or_default() } else { p.national_stadium.clone() },
            ),
        ];
        if p.national_stadium_capacity > 0 {
            rows.push(fact("Stadium city and capacity", format!("{}, {}", p.national_stadium_city, thousands(p.national_stadium_capacity))));
        }
        rows.extend([
            fact("Reputation", rating(r.reputation)).tip("How the national team and the nation's football are seen abroad."),
            fact("Youth rating", rating(r.youth_rating)).tip("How good the young players the nation produces are."),
            fact("Game importance", rating(r.game_importance)).tip("How much football matters there: crowds, money and attention."),
            fact("Coefficient", format!("{:.1} (rank {rank})", p.coefficient))
                .tip("Points from the continental cups over five seasons; the rank decides the places."),
        ]);
        out.push(facts(&n.name, rows));
        let comps: Vec<_> = world.competitions.iter().filter(|c| c.nation == n.code).collect();
        let comp_rows = comps
            .iter()
            .map(|c| {
                row(vec![
                    cell(c.name.clone()),
                    cell(match (c.kind, c.tier) {
                        (CompetitionKind::League, Some(t)) => format!("League, tier {t}"),
                        _ => "Cup".to_string(),
                    }),
                    cell(if c.kind == CompetitionKind::League { c.club_ids.len().to_string() } else { String::new() }),
                    cell(c.format.clone()),
                ])
            })
            .collect();
        out.push(table("Competitions", &["Name", "Kind", "Clubs", "Format"], comp_rows, "No competitions."));
        let mut clubs: Vec<_> = world.clubs.iter().filter(|c| c.nation == n.code).collect();
        clubs.sort_by(|a, b| b.reputation.cmp(&a.reputation).then(a.id.cmp(&b.id)));
        let club_rows = clubs
            .iter()
            .take(12)
            .map(|c| {
                let st = world.stadium(c.stadium_id);
                row(vec![
                    ccell(world, c.id),
                    cell(world.competition(c.competition_id).map(|k| k.short_name.clone()).unwrap_or_default()),
                    cell(st.map(|s| s.name.clone()).unwrap_or_default()),
                    cell(st.map(|s| thousands(s.capacity)).unwrap_or_default()),
                    cell(c.reputation.to_string()),
                ])
            })
            .collect();
        out.push(table("Biggest clubs", &["Club", "Division", "Stadium", "Capacity", "Reputation"], club_rows, "No clubs."));
    }
    let rows = ranked
        .iter()
        .enumerate()
        .map(|(i, n)| {
            let top = top_division(&n.code);
            row(vec![
                cell((i + 1).to_string()),
                cell(n.name.clone()),
                cell(format!("{:.1}", n.record.profile.coefficient)),
                cell(n.record.reputation.to_string()),
                cell(n.record.youth_rating.to_string()),
                cell(n.record.game_importance.to_string()),
                cell(top.map(|c| c.name.clone()).unwrap_or_default()),
                cell(top.map(|c| c.club_ids.len().to_string()).unwrap_or_default()),
            ])
            .act(act("Open", "show").arg("nation", n.code.clone()))
        })
        .collect();
    out.push(table(
        "Nations by coefficient",
        &["", "Nation", "Coefficient", "Reputation", "Youth", "Importance", "Top division", "Clubs"],
        rows,
        "This world has no nations with leagues.",
    ));
    out
}

fn thousands(n: u32) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, ch) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(ch);
    }
    out
}

fn rules_tab(world: &World, career: &Career) -> Vec<Block> {
    let club = career.club_id;
    let mut comps: Vec<Id> = vec![world.club(club).map(|c| c.competition_id).unwrap_or(0)];
    for f in career.season.fixtures.iter().filter(|f| f.kind != FixtureKind::Friendly && (f.home == club || f.away == club)) {
        if !comps.contains(&f.competition_id) {
            comps.push(f.competition_id);
        }
    }
    let mut out =
        vec![note("The rules of the competitions your club is in this season. Where the database sets no rule of its own, the standard one applies.")];
    for id in comps {
        let Some(c) = world.competition(id) else { continue };
        let r = &c.record.rules;
        let yes = |b: Option<bool>, d: bool| if b.unwrap_or(d) { "Yes" } else { "No" };
        let mut rows = vec![
            fact("Kind", if c.kind == CompetitionKind::League { "League".to_string() } else { format!("{:?}", c.kind) }),
            fact(
                "Squad limit",
                r.squad_limit.map(|v| v.to_string()).unwrap_or_else(|| {
                    if c.tier.is_some_and(|t| t <= 2) {
                        "25 (21 and under are free)".into()
                    } else {
                        "None".into()
                    }
                }),
            ),
            fact(
                "Homegrown players required",
                r.homegrown_min.map(|v| v.to_string()).unwrap_or_else(|| if c.tier.is_some_and(|t| t <= 2) { "8".into() } else { "None".into() }),
            ),
            fact("Foreign players allowed", r.foreign_limit.map(|v| v.to_string()).unwrap_or_else(|| "No limit".into())),
            fact("Matchday squad", r.matchday_squad.map(|v| v.to_string()).unwrap_or_else(|| "Standard".into())),
            fact("Substitutions", r.substitutions.map(|v| v.to_string()).unwrap_or_else(|| "Standard".into())),
            fact("Yellow cards for a ban", r.yellow_limit().to_string()),
            fact("Ban for a straight red", format!("{} matches", r.red_ban())),
        ];
        if c.kind == CompetitionKind::League {
            rows.push(fact("Promoted automatically", c.auto_promotion.to_string()));
            rows.push(fact("Play-off places", c.playoff_places.map(|(a, b)| format!("{a} to {b}")).unwrap_or_else(|| "None".into())));
            rows.push(fact("Relegated", c.relegation.to_string()));
        } else {
            rows.push(fact("Extra time", yes(r.extra_time, true)));
            rows.push(fact("Penalties", yes(r.penalties, true)));
            rows.push(fact("Away goals", yes(r.away_goals, false)));
        }
        if let Some(p) = c.record.money.prize_pot {
            rows.push(fact("Prize pot", market::money(p)));
        }
        if let Some(t) = c.record.money.tv_weekly {
            rows.push(fact("Television money", format!("{} a week", market::money(t))));
        }
        out.push(facts(&c.name, rows));
    }
    out
}

fn search_tab(world: &World, career: &Career, args: &Value) -> Vec<Block> {
    let q = args.get("q").and_then(|v| v.as_str()).unwrap_or("").trim().to_lowercase();
    let mut out = vec![actions("", vec![act("Search", "show").input(text_input("q", "A player, a club or a member of staff", &q)).primary()])];
    if q.len() < 2 {
        out.push(note("Type at least two letters of a name."));
        return out;
    }
    let hit = |s: &str| s.to_lowercase().contains(&q);
    let mut players: Vec<_> = world.players.iter().filter(|p| hit(&p.person.full_name())).collect();
    players.sort_by_key(|p| (std::cmp::Reverse(p.reputation.current), p.id));
    let total = players.len();
    let rows = players
        .iter()
        .take(25)
        .map(|p| {
            row(vec![
                pcell(world, p.id),
                cell(format!("{:?}", p.position)),
                cell(world.age(&p.person).to_string()),
                p.club_id.map(|c| ccell(world, c)).unwrap_or_else(|| cell("Free agent")),
                cell(world.nation_name(&p.person.nationality)),
            ])
        })
        .collect();
    out.push(table(&format!("Players ({total})"), &["Player", "Pos", "Age", "Club", "Nation"], rows, "No players by that name."));
    let clubs = world
        .clubs
        .iter()
        .filter(|c| hit(&c.name) || hit(&c.short_name) || hit(&c.nickname) || hit(&c.town))
        .take(15)
        .map(|c| row(vec![ccell(world, c.id), cell(c.town.clone()), cell(world.competition(c.competition_id).map(|k| k.name.clone()).unwrap_or_default())]))
        .collect();
    out.push(table("Clubs", &["Club", "Town", "Division"], clubs, "No clubs by that name."));
    let staff = world
        .staff
        .iter()
        .filter(|s| hit(&s.person.full_name()))
        .take(15)
        .map(|s| {
            row(vec![
                cell(s.person.full_name()),
                cell(s.role.title()),
                s.club_id.map(|c| ccell(world, c)).unwrap_or_else(|| cell("No club")),
                cell(world.age(&s.person).to_string()),
            ])
        })
        .collect();
    out.push(table("Staff", &["Name", "Job", "Club", "Age"], staff, "No staff by that name."));
    let _ = career;
    out
}

const GLOSSARY: [(&str, &str); 35] = [
    ("Cap", "A match played for a national team. A player who plays a competitive match for a nation is tied to it for good."),
    ("International window", "Five times a year (September, October, November, March, June) national teams play two matches. Top divisions stop; called-up players leave their clubs for the week."),
    ("World ranking", "National teams' points: more for beating better teams, in competitive matches and at the finals. It seeds the draws."),
    ("Club Elo", "Every club's live global strength rating, updated after every competitive domestic and continental match with margin and competition weights."),
    ("Club coefficient", "A club's five-season continental points (with a 20% association-coefficient floor), used to seed European qualifying rounds and league-phase pots."),
    ("Ballon d'Or", "Annual global football gala: 30-man shortlist in early September, 100-journalist jury vote on the last Monday of October covering the prior club season and summer internationals."),
    ("European Golden Shoe", "Awarded to Europe's leading top-flight league goalscorer, weighted by association rank (2.0× top 5, 1.5× ranks 6–22, 1.0× others)."),
    ("Euro Nations Series", "The European national teams' league every other autumn: four leagues with promotion and relegation, quarter-finals and a Finals Four in June."),
    ("Euro Crown", "The European championship every four years: 24 teams, hosts plus qualifiers and play-off winners."),
    ("Globe Cup", "The world championship every four years, two years after the Euro Crown: 48 teams from every confederation."),
    ("Ability", "How good a player is now, from 1 to 100, worked out from his attributes for his position."),
    ("Potential", "How good he can become. Scouts and coaches estimate it; they are not always right."),
    ("Condition", "How fresh a player is. It falls in matches and hard training and comes back with rest."),
    ("Sharpness", "Match fitness. It comes from playing and fades without games."),
    ("Familiarity", "How well the team knows a formation, and a player a role. It grows in training and matches."),
    ("Expected goals", "The goals a team's chances were worth, whatever the score was."),
    ("Board confidence", "How the board sees your work, from 0 to 100. Low for long enough and the job is at risk."),
    ("Supporter confidence", "How the fans see the season against what they expected."),
    ("Standing", "How clubs see you as a manager when you apply for a job."),
    ("Squad registration", "The list of senior players allowed to play. Players of 21 or under need no place."),
    ("Homegrown", "Trained at this club, or in this nation, for three years between 15 and 21."),
    ("Work permit", "Needed by players from outside the nation in the top divisions. Refusals can be appealed once a season."),
    ("Release clause", "A fee written into a contract at which the player may talk to the buying club."),
    ("Sell-on clause", "A share of the next fee that goes back to the club that sold him."),
    ("Club option", "The club's right to add a year to a contract."),
    ("Loan recall", "The date from which the parent club may bring a loaned player back."),
    ("Affiliate", "A partner club in a lower division that takes young players on loan without talks."),
    ("Financial rules", "Limits on wages against revenue and on the season's loss, judged when the season ends."),
    ("Transfer embargo", "A ban on paying transfer fees, the penalty for breaking the financial rules twice running."),
    ("Preferred move", "A habit a player brings to matches. Coaches can teach one or train one out."),
    ("Badge", "A coach's qualification, from the national badge to the pro licence."),
    ("International week", "A week when the best players go away with their countries."),
    ("Coefficient", "A nation's points from its clubs' continental results over five seasons. The rank decides how many clubs it sends to the continental cups."),
    ("Youth rating", "How good the young players a nation produces are, from 1 to 100."),
    ("Game importance", "How much football matters in a nation, from 1 to 100: crowds, money and attention."),
];

fn club_elo_tab(world: &World, career: &Career, args: &Value) -> Vec<Block> {
    let ranked = career::elo::ranked(world, career);
    let mine = career.club_id;
    let pick = args.get("elo_nation").and_then(|v| v.as_str()).unwrap_or("");
    let mut nations: Vec<(String, String)> = vec![(String::new(), "All nations".into())];
    let mut seen: Vec<String> = world.clubs.iter().filter(|c| !world.is_reserve_club(c.id)).map(|c| c.nation.clone()).collect();
    seen.sort();
    seen.dedup();
    for code in seen {
        nations.push((code.clone(), world.nation_name(&code)));
    }
    let mut out = vec![
        note("Every senior club in the world ranked by live match-by-match Club Elo. Competitive domestic and continental results move ratings after every match, weighted by competition importance and goal difference; cross-nation European matches calibrate leagues against each other."),
        actions("", vec![act("Filter", "show").input(select("elo_nation", "Nation", nations, pick)).primary()]),
    ];
    if let Some(pos) = ranked.iter().position(|(id, _)| *id == mine) {
        let (_, r) = ranked[pos];
        let entry = career.club_elo.clubs.get(&mine);
        let peak = entry.map(|e| e.peak).unwrap_or(r);
        let delta = entry.map(|e| r - e.month_start).unwrap_or(0.0);
        let prev_rank = entry.map(|e| e.month_start_rank).unwrap_or(0);
        let move_txt = if prev_rank == 0 {
            "—".into()
        } else {
            let diff = i32::from(prev_rank) - (pos as i32 + 1);
            if diff > 0 {
                format!("▲ +{diff}")
            } else if diff < 0 {
                format!("▼ {diff}")
            } else {
                "—".into()
            }
        };
        out.push(facts(
            "Your club's standing",
            vec![
                fact("World rank", format!("#{} of {}", pos + 1, ranked.len())),
                fact("Club Elo", format!("{r:.1}")),
                fact("Month change", format!("{delta:+.1} ({move_txt})")).tone(if delta > 0.5 { "good" } else if delta < -0.5 { "bad" } else { "" }),
                fact("Peak Elo", format!("{peak:.1}")),
            ],
        ));
    }
    let rows: Vec<pages::Row> = ranked
        .iter()
        .enumerate()
        .filter(|(_, (cid, _))| pick.is_empty() || world.club_nation(*cid) == pick)
        .take(100)
        .map(|(global_idx, &(cid, elo_val))| {
            let entry = career.club_elo.clubs.get(&cid);
            let peak = entry.map(|e| e.peak).unwrap_or(elo_val);
            let matches = entry.map(|e| e.matches).unwrap_or(0);
            let delta = entry.map(|e| elo_val - e.month_start).unwrap_or(0.0);
            let prev_rank = entry.map(|e| e.month_start_rank).unwrap_or(0);
            let (mv_txt, mv_tone) = if prev_rank == 0 {
                ("—".to_string(), "")
            } else {
                let d = i32::from(prev_rank) - (global_idx as i32 + 1);
                if d > 0 {
                    (format!("▲ +{d}"), "good")
                } else if d < 0 {
                    (format!("▼ {d}"), "bad")
                } else {
                    ("—".to_string(), "")
                }
            };
            let nation = world.club_nation(cid);
            let div = world
                .club(cid)
                .and_then(|c| world.competition(c.competition_id))
                .map(|k| k.short_name.clone())
                .unwrap_or_default();
            let mut r = row(vec![
                cell((global_idx + 1).to_string()),
                cell(mv_txt).tone(mv_tone),
                ccell(world, cid),
                pages::Cell { text: world.nation_name(nation), nation: Some(nation.to_string()), ..Default::default() },
                cell(div),
                cell(format!("{elo_val:.1}")),
                cell(format!("{delta:+.1}")).tone(if delta > 0.5 { "good" } else if delta < -0.5 { "bad" } else { "" }),
                cell(format!("{peak:.1}")),
                cell(matches.to_string()),
            ]);
            if cid == mine && mine != 0 {
                r = r.tone("good");
            }
            r
        })
        .collect();
    out.push(table(
        "Global Club Elo Ranking (Top 100)",
        &["#", "Move", "Club", "Nation", "League", "Elo", "Δ Month", "Peak", "Played"],
        rows,
        "No clubs found.",
    ));
    out
}

fn club_coeff_tab(world: &World, career: &Career, args: &Value) -> Vec<Block> {
    let ranked_nations = career::euro::ranking(world);
    let pick = args.get("coeff_nation").and_then(|v| v.as_str()).unwrap_or("");
    let mine = career.club_id;
    let mut nations: Vec<(String, String)> = vec![(String::new(), "All associations".into())];
    for code in &ranked_nations {
        nations.push((code.clone(), world.nation_name(code)));
    }
    let recent: Vec<i32> = career.euro_record.seasons.iter().rev().take(5).copied().collect();
    let mut clubs: Vec<(Id, f32, bool, String)> = world
        .clubs
        .iter()
        .filter(|c| !world.is_reserve_club(c.id) && (ranked_nations.is_empty() || ranked_nations.contains(&c.nation)))
        .map(|c| {
            let total = career::euro::club_coefficient(world, career, c.id);
            let floor = career::euro::nation_coefficient(world, &c.nation) * 0.2;
            let pts_vec = career.euro_record.club_points.get(&c.id);
            let own: f32 = pts_vec.map(|v| v.iter().filter(|(y, _)| recent.contains(y)).map(|(_, p)| *p).sum()).unwrap_or(0.0);
            let missing = 5usize.saturating_sub(recent.len()) as f32;
            let base = (f32::from(c.reputation) - 45.0).max(0.0) * 1.6 * missing / 5.0;
            let floor_active = floor > own + base + 0.001;
            let seasons_txt = if let Some(v) = pts_vec {
                let parts: Vec<String> = v.iter().filter(|(y, _)| recent.contains(y)).map(|(_, p)| format!("{p:.1}")).collect();
                if parts.is_empty() { "Starting base".into() } else { parts.join(" · ") }
            } else {
                "Starting base".into()
            };
            (c.id, total, floor_active, seasons_txt)
        })
        .collect();
    clubs.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));

    let rows: Vec<pages::Row> = clubs
        .iter()
        .enumerate()
        .filter(|(_, (cid, _, _, _))| pick.is_empty() || world.club_nation(*cid) == pick)
        .take(100)
        .map(|(i, (cid, coeff, floor_active, seasons_txt))| {
            let nation = world.club_nation(*cid);
            let pot = match i {
                0..=8 => "Pot 1",
                9..=17 => "Pot 2",
                18..=26 => "Pot 3",
                27..=35 => "Pot 4",
                _ => "—",
            };
            let mut r = row(vec![
                cell((i + 1).to_string()),
                ccell(world, *cid),
                pages::Cell { text: world.nation_name(nation), nation: Some(nation.to_string()), ..Default::default() },
                cell(format!("{coeff:.3}")),
                cell(seasons_txt.clone()),
                cell(if *floor_active { "20% assoc floor" } else { "Club points" }),
                cell(pot),
            ]);
            if *cid == mine && mine != 0 {
                r = r.tone("good");
            }
            r
        })
        .collect();

    vec![
        note("UEFA-style five-season club coefficients: two points per win and one per draw in European competition (halved in qualifying) plus stage bonuses, with a 20% association-coefficient floor. Used to seed European qualifying rounds and league-phase pots."),
        actions("", vec![act("Filter", "show").input(select("coeff_nation", "Association", nations, pick)).primary()]),
        table(
            "European Club Coefficient Ranking (Top 100)",
            &["#", "Club", "Nation", "5-yr Coeff", "Seasons", "Basis", "Proj. Pot"],
            rows,
            "No clubs available.",
        ),
    ]
}

pub fn page(world: &World, career: &Career, args: &Value) -> Page {
    let h = &career.extra.worldhub;
    let onoff = |b: bool| if b { "on" } else { "off" }.to_string();
    let opts = || vec![("on".to_string(), "Yes".to_string()), ("off".to_string(), "No".to_string())];
    let holiday_tab = if career.sacked {
        vec![note("You have no club to leave. Let the days pass from the job centre.")]
    } else {
        vec![
            note("Go away and leave the club to your staff. Matches are played with the team the assistant picks, the days go by, and you come back on the date you choose, or sooner if something below calls you back. The end of the season always calls you back."),
            facts("Call me back when", vec![fact("A club bids for one of my players", if h.stop_on_bid { "Yes" } else { "No" }), fact("A player is injured for two weeks or more", if h.stop_on_injury { "Yes" } else { "No" })]),
            actions(
                "",
                vec![
                    act("Go on holiday (choose days, date or calendar)", "holiday_picker").primary(),
                    act("Quick holiday by days", "holiday").input(number("days", "Days away", 7, 1, 180)),
                    act("Change what calls me back", "settings").input(select("bid", "A bid for one of my players", opts(), &onoff(h.stop_on_bid))).input(select("injury", "A serious injury", opts(), &onoff(h.stop_on_injury))),
                ],
            ),
        ]
    };
    let glossary = vec![table("What the words mean", &["Word", "Meaning"], GLOSSARY.iter().map(|(a, b)| row(vec![cell(*a), cell(*b)])).collect(), "")];
    let mut tabs = vec![
        tab("search", "Search", search_tab(world, career, args)),
        tab("club_elo", "Club Elo", club_elo_tab(world, career, args)),
        tab("club_coeff", "Club coefficients", club_coeff_tab(world, career, args)),
        tab("nations", "Nations", nations_tab(world, args)),
        tab("international", "International", international_tab(world, career)),
        tab("rules", "Competition rules", rules_tab(world, career)),
        tab("holiday", "Holiday", holiday_tab),
        tab("glossary", "Glossary", glossary),
    ];
    let open = if args.get("elo_nation").is_some() {
        "club_elo"
    } else if args.get("coeff_nation").is_some() {
        "club_coeff"
    } else if args.get("nation").is_some() {
        "nations"
    } else {
        args.get("tab").and_then(|v| v.as_str()).unwrap_or("")
    };
    if let Some(i) = tabs.iter().position(|t| t.key == open) {
        let t = tabs.remove(i);
        tabs.insert(0, t);
    }
    Page {
        title: "World".into(),
        intro: "Global Club Elo ranking, UEFA-style club & nation coefficients, international football, competition rules, search, glossary and holidays."
            .into(),
        tabs,
        ..Default::default()
    }
}

pub fn run(world: &mut World, career: &mut Career, pack: &Pack, command: &str, args: &Value) -> Result<String, String> {
    match command {
        "holiday" => holiday(world, career, pack, pages::arg_i64(args, "days")?),
        "holiday_until" => {
            let date = args.get("date").and_then(|v| v.as_str()).ok_or("Missing return date.")?;
            holiday_until(world, career, pack, date)
        }
        "settings" => {
            career.extra.worldhub.stop_on_bid = args.get("bid").and_then(|v| v.as_str()) == Some("on");
            career.extra.worldhub.stop_on_injury = args.get("injury").and_then(|v| v.as_str()) == Some("on");
            Ok("Saved.".into())
        }
        _ => Err("Unknown command.".into()),
    }
}
