//! Facts from the running season: results, injuries, transfers, the
//! dressing room, the board and the press. Called from the career's daily
//! loop; nothing here needs a language model.

use super::facts::{Draft, Group, Scope, Topic, Truth};
use super::{name, relations, Who};
use crate::career::market::{self, DealKind};
use crate::career::{Career, FixtureKind};
use crate::matchsim::MatchOutcome;
use crate::model::{Id, SquadRole, StaffRole, World};
use crate::rng::{hash_str, Rng};

fn club_name(world: &World, id: Id) -> String {
    world.club(id).map(|c| c.name.clone()).unwrap_or_default()
}

fn player_name(world: &World, id: Id) -> String {
    world.player(id).map(|p| p.person.full_name()).unwrap_or_default()
}

/// After any fixture is played.
pub fn on_result(world: &World, career: &mut Career, idx: usize, outcome: &MatchOutcome) {
    let f = career.season.fixtures[idx].clone();
    let Some(r) = f.result.clone() else { return };
    let today = career.date;
    let user = career.club_id;
    let comp = if f.kind == FixtureKind::Friendly {
        "friendly".to_string()
    } else {
        world.competition(f.competition_id).map(|c| c.short_name.clone()).filter(|n| !n.is_empty()).unwrap_or_else(|| f.kind_word().to_string())
    };
    let (h, a) = (club_name(world, f.home), club_name(world, f.away));
    let score = match r.penalties {
        Some((ph, pa)) => format!("{h} {}-{} {a} ({comp}, {ph}-{pa} on penalties)", r.home_goals, r.away_goals),
        None => format!("{h} {}-{} {a} ({comp})", r.home_goals, r.away_goals),
    };

    if f.home == user || f.away == user {
        let mut scorers: Vec<String> = Vec::new();
        let mut about = Vec::new();
        for g in &r.goals {
            let n = player_name(world, g.player);
            if !n.is_empty() && !scorers.contains(&n) {
                scorers.push(n);
                about.push(Who::Player(g.player));
            }
        }
        let text = if scorers.is_empty() { format!("{score}.") } else { format!("{score}. Scorers: {}.", scorers.join(", ")) };
        let mut d = Draft::new(Topic::Result, Scope::Public, 3, text).club(f.home).club(f.away).about(Who::User);
        for w in about {
            d = d.about(w);
        }
        career.talk.add(today, d);
        if career.seat.manager && f.kind != crate::career::FixtureKind::Friendly {
            career.talk.press_due = Some(f.id);
            crate::career::agenda::ensure_post_match_press(world, career, f.id, f.ko() + 125);
        }
        super::memory::after_match(world, career, &f, outcome);
        super::film::after_match(world, career, &f, outcome);

        let side = usize::from(f.away == user);
        for line in outcome.players.iter().filter(|l| usize::from(l.team) == side) {
            let n = player_name(world, line.id);
            if let Some(days) = line.injury_days {
                career.talk.add(
                    today,
                    Draft::new(Topic::Injury, Scope::Group(Group::Club(user)), 2, format!("{n} is injured and out for about {days} days."))
                        .about(Who::Player(line.id))
                        .club(user),
                );
            }
            if line.red {
                career.talk.add(
                    today,
                    Draft::new(Topic::Discipline, Scope::Public, 2, format!("{n} was sent off against {}.", if side == 0 { &a } else { &h }))
                        .about(Who::Player(line.id))
                        .club(user),
                );
            }
        }
    } else if matches!(f.kind, FixtureKind::Cup | FixtureKind::Playoff) {
        // A giant-killing is news everywhere.
        if let Some(w) = r.winner() {
            let (winner, loser) = if w == 0 { (f.home, f.away) } else { (f.away, f.home) };
            let tier = |c: Id| world.club(c).map(|c| c.tier).unwrap_or(5);
            if tier(winner) >= tier(loser) + 2 {
                career.talk.add(today, Draft::new(Topic::Result, Scope::Public, 3, format!("Giant-killing: {score}.")).club(winner).club(loser));
            }
        }
    }
}

/// League games the club has played this season and points from the last five.
fn games_and_form(career: &Career, club: Id) -> (u16, i32) {
    let mut played: Vec<&crate::career::Fixture> =
        career.season.fixtures.iter().filter(|f| f.kind == FixtureKind::League && f.result.is_some() && (f.home == club || f.away == club)).collect();
    played.sort_by_key(|f| f.date);
    let pts = played
        .iter()
        .rev()
        .take(5)
        .map(|f| {
            let r = f.result.as_ref().unwrap();
            let (gf, ga) = if f.home == club { (r.home_goals, r.away_goals) } else { (r.away_goals, r.home_goals) };
            match gf.cmp(&ga) {
                std::cmp::Ordering::Greater => 3,
                std::cmp::Ordering::Equal => 1,
                std::cmp::Ordering::Less => 0,
            }
        })
        .sum();
    (played.len() as u16, pts)
}

pub fn mood_word(m: i8) -> &'static str {
    match m {
        40.. => "delighted",
        15..=39 => "happy",
        -14..=14 => "settled",
        -39..=-15 => "unhappy",
        _ => "very unhappy",
    }
}

/// Expire any post-match press conference from a previous day with hybrid consequences:
/// first/normal skip -> assistant quietly steps in; big match or repeat no-show -> media snub story.
fn expire_stale_press(world: &World, career: &mut Career) {
    let Some(fid) = career.talk.press_due else { return };
    let today = career.date;
    let fixture = career.season.fixtures.iter().find(|f| f.id == fid).cloned();
    let stale = fixture.as_ref().is_none_or(|f| f.date < today);
    if !stale {
        return;
    }
    career.talk.press_due = None;
    crate::career::agenda::clear_post_match_press(career, fid);
    if !career.seat.manager || crate::career::duties::delegated(career, crate::career::duties::Duty::PressConferences) {
        return;
    }
    let Some(f) = fixture else { return };
    let user = career.club_id;
    let opp_id = if f.home == user { f.away } else { f.home };
    let opp = world.club(opp_id).map(|c| c.short_name.clone()).unwrap_or_else(|| "the opposition".into());
    let gd = f
        .result
        .as_ref()
        .map(|r| {
            if f.home == user {
                i32::from(r.home_goals) - i32::from(r.away_goals)
            } else {
                i32::from(r.away_goals) - i32::from(r.home_goals)
            }
        })
        .unwrap_or(0);
    let is_rival = world.club(user).is_some_and(|c| c.rival_ids.contains(&opp_id));
    let big_match = f.knockout || is_rival || gd <= -3;
    let repeat_snub = career.talk.press_snubs >= 1;
    career.talk.press_snubs = career.talk.press_snubs.saturating_add(1);
    if big_match || repeat_snub {
        crate::career::news::club_story(
            world,
            career,
            crate::career::news::Category::Press,
            &format!("Manager skips post-match press duties after {opp} clash"),
            &format!("Reporters were left waiting after the {opp} match as the manager bypassed the press room without comment."),
            40,
        );
        crate::career::board::shift_confidence(career, user, -1.5, "Skipped the post-match press conference");
        career.message(
            "Press office",
            &format!("Missed post-match press conference ({opp})"),
            format!("You didn't attend the post-match press conference after the {opp} game before the reporters left. The local press have picked up on the snub."),
        );
    } else {
        career.message(
            "Assistant manager",
            &format!("Covered post-match press ({opp})"),
            format!("You didn't make it to the press room after the {opp} game, so I stepped in before the reporters packed up and kept things calm."),
        );
    }
}

/// End of each day, after the market.
pub fn daily(world: &World, career: &mut Career) {
    let today = career.date;
    expire_stale_press(world, career);
    next_fixture_fact(world, career);
    transfer_facts(world, career);
    super::negotiate::daily(world, career);
    super::comms::daily(world, career);
    super::life::daily(world, career);
    super::initiative::daily(world, career);
    if today.weekday() == 0 {
        super::memory::weekly(world, career);
        weekly_moods(world, career);
        crate::career::dynamics::weekly(world, career);
        dressing_room(world, career);
        table_fact(world, career);
        press_round(world, career);
        career.talk.prune(today);
    }
    if today.day == 1 {
        board_facts(world, career);
    }
}

/// One line about a match, as everyone says it: "Next: A v B, 12 Nov, league, at Ground."
pub fn fixture_line(world: &World, f: &crate::career::Fixture) -> String {
    let club = |c: Id| world.club(c).map(|x| x.name.clone()).unwrap_or_default();
    let venue = world.club(f.home).and_then(|c| world.stadium(c.stadium_id)).map(|s| s.name.clone()).unwrap_or_default();
    let ko = if f.kickoff > 0 {
        format!(" kick-off {}", crate::career::tv::clock(f.kickoff))
    } else {
        format!(" kick-off {} (time to be confirmed)", crate::career::tv::clock(f.ko()))
    };
    format!("Next: {} v {}, {},{ko}, {}, at {venue}.", club(f.home), club(f.away), super::day_text(f.date), f.occasion(world))
}

/// The next match of the player's club is public, and is kept up to date for
/// the week before it. Anyone can read the fixture list, so anyone can answer.
fn next_fixture_fact(world: &World, career: &mut Career) {
    let today = career.date;
    let Some(f) = career.next_fixture() else { return };
    if !(0..=7).contains(&today.days_until(f.date)) {
        return;
    }
    let (home, away) = (f.home, f.away);
    let text = fixture_line(world, f);
    let slot = format!("next-fixture-{}", career.club_id);
    if career.talk.facts.iter().any(|x| x.slot.as_deref() == Some(slot.as_str()) && x.text == text) {
        return;
    }
    career.talk.add(today, Draft::new(Topic::Fixture, Scope::Public, 3, text).club(home).club(away).slot(slot));
}

fn transfer_facts(world: &World, career: &mut Career) {
    let today = career.date;
    let user = career.club_id;
    let league = world.club(user).map(|c| c.competition_id);
    let in_league = |c: Option<Id>| c.and_then(|c| world.club(c)).map(|c| Some(c.competition_id) == league).unwrap_or(false);
    let news: Vec<market::News> = career.market.news.iter().filter(|n| n.date == today).cloned().collect();
    for n in news {
        let ours = n.from == Some(user) || n.to == Some(user);
        let importance = if n.fee >= 5_000_000 {
            4
        } else if n.fee >= 1_000_000 || ours {
            3
        } else if in_league(n.from) || in_league(n.to) {
            2
        } else {
            continue;
        };
        let mut d = Draft::new(Topic::Transfer, Scope::Public, importance, n.text.clone()).about(Who::Player(n.player_id));
        for c in [n.from, n.to].into_iter().flatten() {
            d = d.club(c);
        }
        career.talk.add(today, d);
        if n.to == Some(user) && n.fee >= 5_000_000 {
            let who = world.player(n.player_id).map(|p| p.person.full_name()).unwrap_or_else(|| "new signing".into());
            crate::career::agenda::schedule_milestone_press(career, format!("Signing unveiling — {who}"), 1);
        }
    }

    // Interest that has not gone public: who has asked about whom.
    let deals: Vec<market::Deal> = career.market.deals.iter().filter(|d| d.created == today && d.to != user && d.open()).cloned().collect();
    for d in deals {
        let watched = d.from == Some(user)
            || career.market.shortlist.contains(&d.player_id)
            || career.market.deals.iter().any(|x| x.to == user && x.player_id == d.player_id && x.open());
        if !watched {
            continue;
        }
        let what = if d.kind == DealKind::Loan { "a loan for" } else { "signing" };
        let text = format!("{} have asked about {what} {}.", club_name(world, d.to), d.player_name);
        let mut draft = Draft::new(Topic::Transfer, Scope::Private, 3, text).about(Who::Player(d.player_id)).club(d.to);
        if let Some(o) = world.club(d.to) {
            draft = draft.holder(Who::Owner(o.owner_id), "their own bid", Some(60));
        }
        if let Some(from) = d.from {
            draft = draft.club(from);
            if from == user {
                draft = draft.holder(Who::User, "the bid", None);
            }
        }
        if let Some(p) = world.player(d.player_id) {
            draft = draft.holder(Who::Player(p.id), "his agent", Some(30));
            if let Some(ag) = p.agent_id.and_then(|a| world.agents.iter().find(|x| x.id == a)) {
                // A less honest agent leaks interest to drive the price up.
                draft = draft.holder(Who::Agent(ag.id), "the buying club", Some((i32::from(ag.personality.honesty) / 2 - 10) as i8));
            }
        }
        career.talk.add(today, draft);
    }
}

fn weekly_moods(world: &World, career: &mut Career) {
    if !career.seat.at_club() || career.sacked {
        return;
    }
    let user = career.club_id;
    let today = career.date;
    let (games, _form) = games_and_form(career, user);
    let targets = crate::career::dynamics::targets(world, career);
    let squad: Vec<(Id, u16, u8)> = world
        .squad(user)
        .filter(|p| p.squad == SquadRole::Senior)
        .map(|p| (p.id, career.players.get(&p.id).map(|s| s.apps).unwrap_or(0), p.hidden.personality.ambition))
        .collect();
    for &(id, apps, ambition) in &squad {
        // Happiness moves a quarter of the way to where the dynamics say it
        // is heading (playing time, results, promises, contract, friends).
        if let Some(&target) = targets.get(&id) {
            let now = f64::from(career.talk.mood(id));
            let next = now + (f64::from(target) - now) * crate::career::dynamics::happy::WEEKLY_DRIFT();
            career.talk.moods.insert(id, next.round().clamp(-100.0, 100.0) as i8);
        }

        // Promises of playing time come due after four games.
        if let Some(&(apps_then, games_then)) = career.talk.promises.get(&id) {
            let gone = games.saturating_sub(games_then);
            if gone >= 4 {
                career.talk.promises.remove(&id);
                let got = apps.saturating_sub(apps_then);
                let n = player_name(world, id);
                if got * 2 < gone {
                    career.talk.shift_mood(id, -15);
                    relations::adjust(career, Who::Player(id), Who::User, -15, -5, 0);
                    career.talk.add(
                        today,
                        Draft::new(Topic::Promise, Scope::Private, 3, format!("{n} feels the manager broke a promise of more football."))
                            .about(Who::Player(id))
                            .about(Who::User)
                            .club(user)
                            .holder(Who::Player(id), "himself", Some(10))
                            .slot(format!("promise-{id}")),
                    );
                } else {
                    relations::adjust(career, Who::Player(id), Who::User, 5, 3, 0);
                }
            }
        }

        // An unhappy, ambitious player wants out (and his agent knows).
        let slot = format!("leave-{id}");
        let mood = career.talk.mood(id);
        let has = career.talk.facts.iter().any(|f| f.slot.as_deref() == Some(slot.as_str()));
        if mood <= -35 && ambition >= 55 && !has {
            let n = player_name(world, id);
            let mut d = Draft::new(Topic::Morale, Scope::Private, 4, format!("{n} wants to leave {}.", club_name(world, user)))
                .about(Who::Player(id))
                .club(user)
                .holder(Who::Player(id), "himself", Some(30))
                .slot(slot);
            if let Some(ag) = world.player(id).and_then(|p| p.agent_id).and_then(|a| world.agents.iter().find(|x| x.id == a)) {
                d = d.holder(Who::Agent(ag.id), "his client", Some((i32::from(ag.personality.honesty) / 3) as i8));
            }
            career.talk.add(today, d);
        } else if mood > -10 && has {
            career.talk.facts.retain(|f| f.slot.as_deref() != Some(slot.as_str()));
        }
    }
}

/// The dressing room's view of the manager: known to the staff and senior
/// players, blind to the manager until the assistant reports it.
fn dressing_room(world: &World, career: &mut Career) {
    if !career.seat.manager || career.sacked {
        return;
    }
    let user = career.club_id;
    let today = career.date;
    let seniors: Vec<&crate::model::Player> = world.squad(user).filter(|p| p.squad == SquadRole::Senior).collect();
    if seniors.is_empty() {
        return;
    }
    let avg = seniors.iter().map(|p| i32::from(career.talk.mood(p.id))).sum::<i32>() / seniors.len() as i32;
    let text = match avg {
        25.. => "The dressing room is right behind the manager.",
        5..=24 => "The players are broadly happy with the manager.",
        -14..=4 => "The dressing room is split on the manager.",
        _ => "Several players are turning on the manager.",
    };
    let assistant = world.club_staff(user).find(|s| s.role == StaffRole::AssistantManager).map(|s| s.id);
    let mut d = Draft::new(Topic::Morale, Scope::Private, 3, text).about(Who::User).club(user).slot(format!("dressing-{user}"));
    if let Some(a) = assistant {
        d = d.holder(Who::Staff(a), "the players", None);
    }
    let mut senior_ids: Vec<&crate::model::Player> = seniors.clone();
    senior_ids.sort_by_key(|p| std::cmp::Reverse(world.age(&p.person)));
    for p in senior_ids.iter().take(4) {
        d = d.holder(Who::Player(p.id), "the dressing room", Some(40));
    }
    let id = career.talk.add(today, d);

    // Every other week the assistant tells the manager (feedback).
    if (today.to_days() / 7) % 2 == 0 {
        let Some(a) = assistant else { return };
        career.talk.learn(id, Who::User, 80, "assistant's report");
        let mut by_mood: Vec<(i8, Id)> = seniors.iter().map(|p| (career.talk.mood(p.id), p.id)).collect();
        by_mood.sort();
        let mut body = format!("{text}\n\n");
        let low: Vec<String> =
            by_mood.iter().filter(|(m, _)| *m <= -15).take(3).map(|(m, id)| format!("{} is {}.", player_name(world, *id), mood_word(*m))).collect();
        if low.is_empty() {
            body.push_str("Nobody is causing me any worry this week.");
        } else {
            body.push_str("Keep an eye on these: ");
            body.push_str(&low.join(" "));
            body.push_str(" A word with them might help.");
        }
        if let Some((m, id)) = by_mood.last() {
            if *m >= 15 {
                body.push_str(&format!("\n\n{} is in great spirits.", player_name(world, *id)));
            }
        }
        let from = name(world, career, Who::Staff(a));
        career.message(&format!("{from} (assistant manager)"), "Dressing room report", body);
    }
}

/// The league position as a public fact; refreshed weekly and before each
/// press conference.
pub(crate) fn table_fact(world: &World, career: &mut Career) {
    let user = career.club_id;
    let Some(comp) = world.club(user).map(|c| c.competition_id) else { return };
    let table = career.table(comp);
    let Some(pos) = table.iter().position(|r| r.club_id == user) else { return };
    if table[0].played < 2 {
        return;
    }
    let comp_name = world.competition(comp).map(|c| c.short_name.clone()).unwrap_or_default();
    let text = if pos == 0 {
        let gap = table.get(1).map(|r| table[0].points.saturating_sub(r.points)).unwrap_or(0);
        format!("After {} games {} top {comp_name} on {} points, {gap} clear.", table[0].played, club_name(world, user), table[0].points)
    } else {
        format!(
            "After {} games {} lead {comp_name} on {} points; {} are {} with {}.",
            table[pos].played,
            club_name(world, table[0].club_id),
            table[0].points,
            club_name(world, user),
            crate::career::ordinal(pos as u8 + 1),
            table[pos].points
        )
    };
    career.talk.add(career.date, Draft::new(Topic::Table, Scope::Public, 2, text).club(user).club(table[0].club_id).slot(format!("table-{comp}")));
}

fn board_facts(world: &World, career: &mut Career) {
    let user = career.club_id;
    let Some(club) = world.club(user) else { return };
    let conf = career.clubs.get(&user).map(|c| c.board_confidence).unwrap_or(50.0);
    let word = match conf as i32 {
        70.. => "high",
        45..=69 => "fair",
        25..=44 => "low",
        _ => "very low",
    };
    let text = format!("The {} board's confidence in the manager is {word}.", club.name);
    career.talk.add(career.date, Draft::new(Topic::Board, Scope::Group(Group::Board(user)), 3, text).about(Who::User).club(user).slot(format!("board-{user}")));

    // An owner losing money and patience may quietly look for a buyer.
    if !career.seat.owner {
        if let Some(o) = world.owner(club.owner_id) {
            let slot = format!("sell-{user}");
            let has = career.talk.facts.iter().any(|f| f.slot.as_deref() == Some(slot.as_str()));
            if club.finances.balance < 0 && o.personality.patience < 45 && !has {
                let text = format!("{} is quietly looking for someone to buy {}.", o.person.full_name(), club.name);
                career.talk.add(
                    career.date,
                    Draft::new(Topic::Finance, Scope::Private, 4, text)
                        .about(Who::Owner(o.id))
                        .club(user)
                        .holder(Who::Owner(o.id), "himself", Some(60))
                        .slot(slot),
                );
            }
        }
    }
}

/// Journalists publish what they have dug up (true) or made up (false).
fn press_round(world: &World, career: &mut Career) {
    let today = career.date;
    let user = career.club_id;
    let Some(league) = world.club(user).map(|c| c.competition_id) else { return };
    let league_clubs: Vec<Id> = career.season.leagues.get(&league).cloned().unwrap_or_default();
    if world.journalists.is_empty() || league_clubs.is_empty() {
        return;
    }
    let mut rng = Rng::new(career.seed ^ hash_str(&format!("press-{today}")));
    let mut headlines = Vec::new();
    for _ in 0..2 {
        let j = rng.pick(&world.journalists).clone();
        let outlet = world.media_outlets.iter().find(|o| o.id == j.outlet_id);
        let outlet_name = outlet.map(|o| o.name.clone()).unwrap_or_default();
        let sensational = outlet.map(|o| o.sensationalism).unwrap_or(30);
        let candidates: Vec<u32> = career
            .talk
            .facts
            .iter()
            .filter(|f| f.scope != Scope::Public && f.importance >= 3 && f.clubs.iter().any(|c| league_clubs.contains(c)))
            .filter(|f| matches!(f.topic, Topic::Transfer | Topic::Morale | Topic::Finance | Topic::Promise))
            .map(|f| f.id)
            .collect();
        if !candidates.is_empty() && rng.chance(f64::from(j.contacts) / 220.0) {
            let id = *rng.pick(&candidates);
            career.talk.publish(id);
            career.talk.learn(id, Who::Journalist(j.id), 90, "a source");
            if let Some(f) = career.talk.fact(id).cloned() {
                headlines.push(format!("{outlet_name} ({}): {}", j.person.full_name(), f.text));
                let players: Vec<Id> = f.about.iter().filter_map(|w| if let Who::Player(p) = w { Some(*p) } else { None }).collect();
                crate::career::news::press(world, career, &outlet_name, &f.text, f.clubs.clone(), players);
            }
        } else if rng.chance(f64::from(sensational) / 450.0) {
            // A made-up story about a player in the league.
            let club = if rng.chance(0.35) { user } else { *rng.pick(&league_clubs) };
            let squad: Vec<&crate::model::Player> = world.squad(club).filter(|p| p.squad == SquadRole::Senior && p.loan.is_none()).collect();
            if squad.is_empty() {
                continue;
            }
            let p = squad[rng.range_u32(0, squad.len().min(8) as u32) as usize % squad.len()];
            let text = format!("{} is said to be unsettled at {} and open to a move.", p.person.full_name(), club_name(world, club));
            // Only "true-ish" if he really is unhappy at the career's club.
            let truth = if club == user && career.talk.mood(p.id) <= -15 { Truth::Rumour } else { Truth::False };
            career.talk.add(
                today,
                Draft::new(Topic::Morale, Scope::Public, 2, text.clone()).about(Who::Player(p.id)).club(club).truth(truth).holder(
                    Who::Journalist(j.id),
                    "a source",
                    None,
                ),
            );
            headlines.push(format!("{outlet_name} ({}): {text}", j.person.full_name()));
            crate::career::news::press(world, career, &outlet_name, &text, vec![club], vec![p.id]);
        }
    }
    if !headlines.is_empty() {
        career.message("Press office", "What the papers say", headlines.join("\n\n"));
    }
}
