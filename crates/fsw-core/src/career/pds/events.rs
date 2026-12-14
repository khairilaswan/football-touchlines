//! Where event states come from: results, the day's life at the club,
//! memories (talks, press, chats, promises, family news), Match Centre
//! talks and the press room; plus healing, bad influences and finding out.

use std::collections::HashMap;

use super::context::{results, Tagged};
use super::*;
use crate::career::Fixture;
use crate::matchsim::{MatchOutcome, TeamSheet};
use crate::model::SquadRole;
use crate::talk::memory::Kind as Mem;

// ------------------------------------------------------------ memories

/// Called by `talk::memory::remember` for every new memory of a player.
pub fn on_memory(career: &mut Career, who: Who, kind: Mem, with: &[Who], text: &str, e: i8) {
    let Who::Player(id) = who else { return };
    if career.pds.off || career.pds.pending.len() > 400 {
        return;
    }
    career.pds.pending.push(Pending { who: id, kind, text: text.to_string(), e, with_user: with.contains(&Who::User) });
}

/// Turns waiting memories into states (needs the world for character).
pub fn settle(world: &World, career: &mut Career) {
    let pending = std::mem::take(&mut career.pds.pending);
    for m in pending {
        let Some(p) = world.player(m.who) else { continue };
        memory_state(world, career, p, &m);
    }
}

fn memory_state(world: &World, career: &mut Career, p: &Player, m: &Pending) {
    let c = &p.hidden.personality;
    let club = p.club_id.unwrap_or(0);
    let cat = manager_catalyst(world, career, club);
    let me = if m.with_user { Some("you".to_string()) } else { None };
    let text = m.text.as_str();
    let salt = format!("{}-{text}", career.date);
    // Talking to him face to face shows what is on his mind — if he trusts you enough to open up.
    if m.with_user && matches!(m.kind, Mem::Talk | Mem::Praise | Mem::Criticism | Mem::Promise) && club == career.club_id {
        let trust = i32::from(crate::talk::relations::get(world, career, Who::Player(p.id), Who::User).trust);
        if trust >= t::reveal::CHAT_OPEN_TRUST() {
            reveal(career, p.id, "he told you himself", trust >= t::reveal::CHAT_PRIVATE_TRUST());
            if trust >= t::reveal::CLOSE_TRUST() {
                for k in [Kind::Homesick, Kind::Unsettled, Kind::ContractYear] {
                    career.pds.told.insert(told_key(p.id, k));
                    clear_clues_for(career, p.id, k);
                }
            }
        }
    }
    match m.kind {
        Mem::Praise if text.starts_with("a good talk") => {
            try_put(world, career, p, Kind::Inspired, cat, &format!("{text}"), me, &salt);
        }
        Mem::Praise if text.contains("press") => {
            try_put(world, career, p, Kind::ConfidenceBoost, 0.8 * cat, "backed in the press", me, &salt);
        }
        Mem::Praise if text.to_lowercase().contains("captain") => {
            put(world, career, p, Kind::Motivated, 1.0, text, me);
        }
        Mem::Praise => {
            try_put(world, career, p, Kind::ConfidenceBoost, 0.8 * cat, text, me, &salt);
        }
        Mem::Criticism if text.contains("press") => {
            try_put(world, career, p, Kind::Scapegoat, 1.0, "criticised in the press", me, &salt);
        }
        Mem::Criticism => {
            if c.professionalism >= 65 || c.resilience >= 65 {
                try_put(world, career, p, Kind::PointToProve, cat, text, me, &salt);
            } else if c.temperament != 0 && c.temperament <= 40 {
                try_put(world, career, p, Kind::Frustrated, 1.0, text, me, &salt);
            } else {
                try_put(world, career, p, Kind::Scapegoat, 0.6, text, me, &salt);
            }
        }
        Mem::Dropped => {
            let mood = i32::from(career.talk.mood(p.id));
            if c.ambition.max(c.self_confidence) >= 65 && c.professionalism >= 55 {
                try_put(world, career, p, Kind::PointToProve, 1.0, text, None, &salt);
            } else if mood <= t::form::FRUSTRATED_MOOD() {
                try_put(world, career, p, Kind::Frustrated, 1.0, text, None, &salt);
            }
        }
        Mem::Picked => {
            clear(career, p.id, Kind::Frustrated, "back in the side");
        }
        Mem::Promise => {
            try_put(world, career, p, Kind::Motivated, cat, text, me, &salt);
            clear(career, p.id, Kind::Frustrated, "a promise from you");
        }
        Mem::PromiseKept => {
            clear(career, p.id, Kind::Frustrated, "you kept your word");
            try_put(world, career, p, Kind::Motivated, cat, text, me, &salt);
        }
        Mem::PromiseBroken => {
            put(world, career, p, Kind::Frustrated, 1.2, text, None);
            put_manager(career, Kind::CredibilityHit, &format!("broke a promise to {}", p.person.display_name()));
        }
        Mem::Personal if text.contains("father") => {
            put(world, career, p, Kind::ProudFather, 1.0, text, None);
        }
        Mem::Personal if text.contains("ill") => {
            put(world, career, p, Kind::FamilyWorries, 1.0, text, None);
        }
        Mem::Leave => {
            clear(career, p.id, Kind::Distracted, "time off helped");
            clear(career, p.id, Kind::FamilyWorries, "time off helped");
        }
        Mem::Activity if m.e < 0 && text.contains("move") => {
            try_put(world, career, p, Kind::Distracted, 1.0, text, None, &salt);
        }
        Mem::Ignored if text.contains("gave up") => {
            try_put(world, career, p, Kind::Frustrated, 1.0, text, None, &salt);
        }
        _ => {}
    }
}

pub(crate) fn told_key(player: Id, kind: Kind) -> String {
    format!("{player}:{kind:?}")
}

// ------------------------------------------------------------ Match Centre and press

/// A Match Centre team talk moved a player's happiness by `d`.
pub fn match_centre_talk(world: &World, career: &mut Career, player: Id, d: i32, before: bool) {
    let Some(p) = world.player(player) else { return };
    let cat = manager_catalyst(world, career, career.club_id) * talk_power(world, career);
    let salt = format!("mc-{before}");
    match (before, d) {
        (true, d) if d >= 2 => {
            try_put(world, career, p, Kind::Inspired, cat, "your team talk", Some("you".into()), &salt);
        }
        (false, d) if d >= 2 => {
            try_put(world, career, p, Kind::ConfidenceBoost, 0.6 * cat, "your words after the match", Some("you".into()), &salt);
        }
        (false, d) if d <= -2 => {
            if p.hidden.personality.professionalism >= 65 {
                try_put(world, career, p, Kind::PointToProve, cat, "stung by your words after the match", Some("you".into()), &salt);
            } else {
                try_put(world, career, p, Kind::Frustrated, 0.6, "your words after the match", Some("you".into()), &salt);
            }
        }
        _ => {}
    }
}

/// An answer in a press conference; returns a note for the room when it
/// starts something.
pub fn press_answer(world: &World, career: &mut Career, approach: crate::talk::chat::Approach, heat: i32) -> Option<String> {
    use crate::talk::chat::Approach as A;
    match approach {
        A::MindGames => {
            let f = career.next_fixture()?.clone();
            let opp = if f.home == career.club_id { f.away } else { f.home };
            let calm = club_manager(world, opp).map(|m| (m.personality.pressure.max(1) + m.personality.temperament.max(1)) / 2).unwrap_or(50);
            let kind = if calm < 50 { Kind::RivalMindGames } else { Kind::RivalFiredUp };
            career.pds.mind_games.retain(|x| x.0 != opp);
            career.pds.mind_games.push((opp, kind));
            let name = world.club(opp).map(|c| c.short_name.clone()).unwrap_or_default();
            Some(if kind == Kind::RivalMindGames { format!("That could get under {name}'s skin.") } else { format!("{name} might use that as motivation.") })
        }
        A::BackPlayers if heat >= 4 => {
            let club = career.club_id;
            put_team(career, club, Kind::SiegeMentality, 1.0, "you stood by them under fire in the press")
                .then(|| "The dressing room will rally round that.".to_string())
        }
        _ => None,
    }
}

// ------------------------------------------------------------ after a match

fn tie_lost(fixture: &Fixture, all: &[Fixture], outcome: &MatchOutcome, side: usize) -> Option<bool> {
    if !fixture.knockout || fixture.leg == 1 {
        return None;
    }
    let mut goals = [outcome.home_goals as i32, outcome.away_goals as i32];
    if fixture.leg == 2 {
        let c = fixture.carried(all);
        goals[0] += i32::from(c[0]);
        goals[1] += i32::from(c[1]);
    }
    let winner = if goals[0] != goals[1] { usize::from(goals[1] > goals[0]) } else { outcome.penalties.map(|(h, a)| usize::from(a > h))? };
    Some(winner != side)
}

/// After any fixture: states tick down, results start new ones, and the
/// human club gets a report of who stood out and why.
pub fn after_match(world: &World, career: &mut Career, fixture: &Fixture, home: &TeamSheet, away: &TeamSheet, outcome: &MatchOutcome) {
    if fixture.kind == crate::career::FixtureKind::Friendly {
        return;
    }
    let today = career.date;
    for (side, sheet) in [(0usize, home), (1usize, away)] {
        let club = sheet.club_id;
        let opp_id = if side == 0 { away.club_id } else { home.club_id };
        let opp = if side == 0 { &away.short_name } else { &home.short_name };
        let lines: Vec<&crate::matchsim::PlayerMatchStats> = outcome.players.iter().filter(|l| usize::from(l.team) == side).collect();
        let ids: Vec<Id> = lines.iter().map(|l| l.id).collect();
        for l in &lines {
            if l.minutes > 0 {
                let v = career.pds.minutes.entry(l.id).or_default();
                v.push((today, l.minutes));
                v.retain(|x| x.0.days_until(today) <= 35);
            }
        }
        match_played(career, club, &ids);
        career.pds.mind_games.retain(|x| x.0 != club);
        if career.pds.off || !tracked(world, career, club) {
            continue;
        }
        let squad: HashMap<Id, &Player> = world.squad(club).map(|p| (p.id, p)).collect();
        let salt = format!("m{}", fixture.id);
        for l in &lines {
            let Some(p) = squad.get(&l.id).copied() else { continue };
            if l.goals >= 3 {
                put(world, career, p, Kind::HatTrickHero, 1.0, &format!("hat-trick v {opp}"), None);
            } else if l.rating >= t::form::CONFIDENCE_RATING() && l.minutes >= 45 {
                let already_confident = has(career, l.id, Kind::ConfidenceBoost);
                if already_confident
                    && p.hidden.personality.professionalism > 0
                    && p.hidden.personality.professionalism <= 45
                    && p.hidden.personality.ambition < 70
                {
                    try_put(world, career, p, Kind::Complacent, 0.9, &format!("feeling untouchable after {:.1} v {opp}", l.rating), None, &salt);
                } else {
                    try_put(world, career, p, Kind::ConfidenceBoost, 1.0, &format!("rated {:.1} v {opp}", l.rating), None, &salt);
                }
            }
            // State chain: PointToProve resolves on the pitch (proves it -> FaithRestored; flops -> Frustrated/Scapegoat).
            if has(career, l.id, Kind::PointToProve) && l.minutes >= 45 {
                if l.rating >= 7.8 {
                    clear(career, l.id, Kind::PointToProve, &format!("proved his point v {opp}"));
                    put(world, career, p, Kind::FaithRestored, 1.0, &format!("proved his point with {:.1} v {opp}", l.rating), None);
                } else if l.rating <= t::peak::FLOP() {
                    clear(career, l.id, Kind::PointToProve, &format!("came up short v {opp}"));
                    try_put(world, career, p, Kind::Frustrated, 0.9, &format!("tried too hard and struggled v {opp}"), None, &salt);
                }
            }
            if l.goals > 0 {
                let s = career.players.get(&l.id);
                if s.is_some_and(|s| s.goals == u16::from(l.goals) && s.apps > t::form::PRESSURE_APPS()) {
                    let fee = career.market.history.iter().rev().find(|n| n.player_id == p.id && n.to == Some(club)).map(|n| n.fee).unwrap_or(0);
                    if fee >= t::form::PRESSURE_FEE() {
                        put(world, career, p, Kind::FaithRestored, 1.0, &format!("first goal for the club v {opp}"), None);
                    }
                }
            }
            if side == 0 && !fixture.neutral && l.goals >= 2 && l.rating >= 8.0 {
                try_put(world, career, p, Kind::FanFavourite, 1.0, &format!("the crowd sang his name v {opp}"), None, &salt);
            }
            if l.injury_days.is_some_and(|d| d >= t::form::LONG_INJURY()) {
                career.pds.long_injured.insert(l.id);
                career.pds.season_long_injured.insert(l.id);
            }
            if fixture.knockout && l.rating >= t::peak::TOURNAMENT_RATING() && l.minutes >= 45 {
                let key = format!("{}:{}", l.id, fixture.competition_id);
                let n = {
                    let e = career.pds.cup_form.entry(key).or_insert(0);
                    *e += 1;
                    *e
                };
                if n >= 2 && !has(career, l.id, Kind::TournamentHero) {
                    put(world, career, p, Kind::TournamentHero, 1.0, "a breakout cup run", None);
                }
            }
            if l.red {
                // Down to ten: the rest close ranks for the next games.
                let c = club;
                if career.players.get(&l.id).is_some() && !career.pds.teams.get(&c).is_some_and(|v| v.iter().any(|s| s.kind == Kind::SiegeMentality)) {
                    put_team(career, c, Kind::SiegeMentality, 0.8, &format!("a red card v {opp}"));
                }
            }
        }
        if let Some(lost) = tie_lost(fixture, &career.season.fixtures, outcome, side) {
            let rep = |c: Id| world.club(c).map(|x| i32::from(x.reputation)).unwrap_or(50);
            if lost {
                let heroes: Vec<Id> = career
                    .pds
                    .players
                    .iter()
                    .filter(|(id, l)| squad.contains_key(id) && l.iter().any(|s| s.kind == Kind::TournamentHero))
                    .map(|(id, _)| *id)
                    .collect();
                for id in heroes {
                    clear(career, id, Kind::TournamentHero, "out of the cup");
                }
                career.pds.cup_form.retain(|k, _| {
                    !k.ends_with(&format!(":{}", fixture.competition_id)) || !squad.contains_key(&k.split(':').next().and_then(|x| x.parse().ok()).unwrap_or(0))
                });
                clear_team(career, club, Kind::CupRunBelief, "out of the cup");
                career.pds.grudges.retain(|g| !(g.0 == club && g.1 == opp_id));
                career.pds.grudges.push((club, opp_id, today.add_days(400)));
            } else if rep(opp_id) >= rep(club) + 10 {
                put_team(career, club, Kind::CupRunBelief, 1.0, &format!("knocked out {opp}"));
            }
        }
    }
    let ours = career.club_id;
    if fixture.home == ours || fixture.away == ours {
        let side = usize::from(fixture.away == ours);
        report(world, career, fixture, [home, away], outcome, side);
        manager_after(world, career, fixture, outcome, side);
    }
}

fn tracked(world: &World, career: &Career, club: Id) -> bool {
    club == career.club_id || career.active_leagues.is_empty() || world.club(club).is_some_and(|c| career.active_leagues.contains(&c.competition_id))
}

fn manager_after(world: &World, career: &mut Career, fixture: &Fixture, outcome: &MatchOutcome, side: usize) {
    if !career.seat.manager {
        return;
    }
    let res = results(career, career.club_id);
    let losses = res.iter().rev().take_while(|r| r.1 == 'L').count();
    let wins = res.iter().rev().take_while(|r| r.1 == 'W').count();
    let board = career.clubs.get(&career.club_id).map(|c| c.board_confidence).unwrap_or(50.0);
    if losses >= 3 && board < 45.0 {
        put_manager(career, Kind::UnderPressure, &format!("{losses} defeats in a row"));
    } else if wins >= 2 && career.pds.manager.iter().any(|s| s.kind == Kind::UnderPressure) {
        clear_manager(career, Kind::UnderPressure, "back-to-back wins");
    }
    let rn = fixture.round_name.to_lowercase();
    if fixture.knockout && rn.contains("final") && !rn.contains("semi") && !rn.contains("quarter") && outcome.winner() == Some(side) && fixture.leg != 1 {
        let comp = world.competitions.iter().find(|c| c.id == fixture.competition_id).map(|c| c.name.clone()).unwrap_or_else(|| "a trophy".into());
        put_manager(career, Kind::RespectedVoice, &format!("won the {comp}"));
    }
}

fn headline(rating: f32) -> &'static str {
    match rating {
        r if r >= 9.3 => "Played the game of his life",
        r if r >= t::peak::RATING() => "Had a night to remember",
        _ => "Stood out",
    }
}

fn flop_headline(rating: f32) -> &'static str {
    if rating <= 5.0 {
        "Had a nightmare"
    } else {
        "Looked miles off the pace"
    }
}

fn report(world: &World, career: &mut Career, fixture: &Fixture, sheets: [&TeamSheet; 2], outcome: &MatchOutcome, side: usize) {
    let mut lines = Vec::new();
    let mut flops = Vec::new();
    let opp = &sheets[1 - side].short_name;
    for l in &outcome.players {
        let t_side = usize::from(l.team);
        let ours = t_side == side;
        let sheet = sheets[t_side];
        let Some(mp) = sheet.starters.iter().chain(sheet.bench.iter()).find(|m| m.id == l.id) else { continue };

        if l.minutes >= 20 && l.rating >= if ours { t::peak::STANDOUT() } else { t::peak::RATING() } {
            let mut causes: Vec<String> = Vec::new();
            let mut hidden = 0;
            for s in &mp.pds.states {
                let d = pds::def(s.kind);
                if !d.good {
                    continue;
                }
                // A peak shows on the pitch: form and Legend Nights are revealed.
                let shows = matches!(s.kind, Kind::LegendNight | Kind::OnSong | Kind::BigGameBuzz);
                if s.known || (ours && shows) || (shows && l.rating >= t::peak::RATING()) {
                    causes.push(if s.cause.is_empty() { d.name.to_string() } else { format!("{} ({})", d.name, s.cause) });
                } else {
                    hidden += 1;
                }
            }
            for m in outcome.pds.iter().filter(|m| m.player == l.id && m.on) {
                let d = pds::def(m.kind);
                if d.good {
                    let line = format!("{} ({}')", d.name, m.minute);
                    if !causes.contains(&line) {
                        causes.push(line);
                    }
                }
            }
            if hidden > 0 && ours {
                causes.push("and something you did not know about".into());
            }
            let name = mp.name.clone();
            let peak = l.rating >= t::peak::RATING();
            lines.push(PeakLine {
                player: l.id,
                name,
                team: l.team,
                rating: l.rating,
                goals: l.goals,
                assists: l.assists,
                headline: headline(l.rating).into(),
                causes,
                peak,
                flop: false,
            });
            if ours && peak {
                let legend = mp.pds.states.iter().any(|s| s.kind == Kind::LegendNight);
                if legend {
                    career.pds.log.push(LogEntry {
                        d: career.date,
                        who: Holder::Player(l.id),
                        kind: Kind::LegendNight,
                        on: true,
                        cause: format!("{:.1} v {opp}", l.rating),
                        known: true,
                        how: Some("it showed on the pitch".into()),
                    });
                }
            }
        } else if ours && l.minutes >= 25 && l.rating <= t::peak::FLOP() {
            let mut causes: Vec<String> = Vec::new();
            let mut hidden = 0;
            for s in &mp.pds.states {
                let d = pds::def(s.kind);
                if d.good {
                    continue;
                }
                if s.known {
                    causes.push(if s.cause.is_empty() { d.name.to_string() } else { format!("{} ({})", d.name, s.cause) });
                } else {
                    hidden += 1;
                }
            }
            for m in outcome.pds.iter().filter(|m| m.player == l.id && m.on) {
                let d = pds::def(m.kind);
                if !d.good {
                    let line = format!("{} ({}')", d.name, m.minute);
                    if !causes.contains(&line) {
                        causes.push(line);
                    }
                }
            }
            if hidden > 0 {
                causes.push("something you don't know about may be affecting him — worth checking in".into());
            }
            flops.push(PeakLine {
                player: l.id,
                name: mp.name.clone(),
                team: l.team,
                rating: l.rating,
                goals: l.goals,
                assists: l.assists,
                headline: flop_headline(l.rating).into(),
                causes,
                peak: false,
                flop: true,
            });
        }
    }
    lines.sort_by(|a, b| b.rating.total_cmp(&a.rating));
    // Our standouts first; at most two from the other side.
    let mut theirs = 0;
    lines.retain(|l| {
        if usize::from(l.team) == side {
            return true;
        }
        theirs += 1;
        theirs <= 2
    });
    lines.truncate(4);
    flops.sort_by(|a, b| a.rating.total_cmp(&b.rating));
    flops.truncate(2);
    lines.extend(flops);
    // Swings during the match, for our side.
    let mut swings = Vec::new();
    let names: HashMap<Id, String> = sheets[side].starters.iter().chain(sheets[side].bench.iter()).map(|m| (m.id, m.name.clone())).collect();
    let mut team_seen: Vec<Kind> = Vec::new();
    for m in outcome.pds.iter().filter(|m| usize::from(m.team) == side && m.on) {
        let d = pds::def(m.kind);
        let team_wide =
            matches!(m.kind, Kind::SecondWind | Kind::CrowdSurge | Kind::LeadersShout | Kind::InspiredTalk | Kind::ComplacentLead | Kind::ContagiousFear);
        if team_wide {
            if !team_seen.contains(&m.kind) {
                team_seen.push(m.kind);
                swings.push(format!("{}' the side: {}", m.minute, d.name.to_lowercase()));
            }
            continue;
        }
        if matches!(m.kind, Kind::FreshLegsSub | Kind::BookedAndCareful) {
            continue;
        }
        if let Some(n) = names.get(&m.player) {
            swings.push(format!("{}' {n}: {}", m.minute, d.name.to_lowercase()));
        }
    }
    swings.truncate(10);
    let title = format!("{} {}-{} {}", sheets[0].short_name, outcome.home_goals, outcome.away_goals, sheets[1].short_name);
    let _ = world;
    career.pds.reports.push(MatchReport { fixture_id: fixture.id, date: career.date, title, lines, swings });
    if career.pds.reports.len() > REPORTS_MAX {
        career.pds.reports.remove(0);
    }
    if career.pds.log.len() > LOG_MAX {
        let extra = career.pds.log.len() - LOG_MAX;
        career.pds.log.drain(0..extra);
    }
}

// ------------------------------------------------------------ every day

pub fn daily(world: &World, career: &mut Career) {
    settle(world, career);
    expire(career);
    if career.pds.off {
        return;
    }
    heal(world, career);
    if career.date.weekday() == 0 {
        new_managers(world, career);
    }
    if career.date.weekday() == 1 || career.date.weekday() == 4 {
        high_rep_world_events(world, career);
    }
    if !career.seat.at_club() {
        return;
    }
    let club = career.club_id;
    let squad: Vec<&Player> = world.squad(club).filter(|p| p.squad == SquadRole::Senior).collect();
    life(world, career, &squad);
    returns(world, career, &squad);
    bad_influence(world, career, &squad);
    escalations(world, career, &squad);
    finding_out(world, career, &squad);
    standing_changes(world, career, &squad);
    // Pre-match opposition scouting: uncover hidden opponent states within 3 days of kick-off.
    if let Some(f) = career.next_fixture().cloned() {
        let days = career.date.days_until(f.date);
        if (0..=3).contains(&days) {
            let opp = if f.home == club { f.away } else { f.home };
            scout_opponent(world, career, opp);
        }
    }
}

/// Today's life at the club: a night out before a match, an agent's talk of a move.
fn life(world: &World, career: &mut Career, squad: &[&Player]) {
    let today = career.date;
    let club = career.club_id;
    let tomorrow = today.add_days(1);
    let match_tomorrow = career.season.fixtures.iter().any(|f| f.date == tomorrow && (f.home == club || f.away == club) && f.result.is_none());
    let acts: Vec<crate::talk::life::Act> = career.talk.life.log.iter().filter(|a| a.d == today).cloned().collect();
    for a in acts {
        let Who::Player(id) = a.who else { continue };
        let Some(p) = squad.iter().find(|p| p.id == id).copied() else { continue };
        if a.a == crate::talk::life::Activity::NightOut && match_tomorrow {
            let heard = a.heard.is_some();
            for who in std::iter::once(a.who).chain(a.with.iter().copied()) {
                let Who::Player(x) = who else { continue };
                let Some(q) = squad.iter().find(|q| q.id == x).copied() else { continue };
                put(world, career, q, Kind::Hungover, 1.0, &format!("out late the night before a match ({})", a.note.to_lowercase()), None);
                if heard {
                    reveal(career, x, "word got round", true);
                }
            }
        }
        if a.a == crate::talk::life::Activity::Agent && a.note.to_lowercase().contains("move") {
            try_put(world, career, p, Kind::Distracted, 1.0, "talking to his agent about a move", None, "agent");
        }
    }
}

/// Back from a long injury; worn out by minutes.
fn returns(world: &World, career: &mut Career, squad: &[&Player]) {
    let back: Vec<Id> = career.pds.long_injured.iter().copied().filter(|id| career.players.get(id).is_none_or(|s| s.injury_days == 0)).collect();
    for id in back {
        career.pds.long_injured.remove(&id);
        if let Some(p) = squad.iter().find(|p| p.id == id).copied() {
            try_put(world, career, p, Kind::FearOfInjury, 1.0, "back from a long lay-off", None, "return");
        } else if let Some(p) = world.player(id) {
            try_put(world, career, p, Kind::FearOfInjury, 1.0, "back from a long lay-off", None, "return");
        }
    }
    let today = career.date;
    for p in squad {
        let mins: u32 = career
            .pds
            .minutes
            .get(&p.id)
            .map(|v| v.iter().filter(|x| x.0.days_until(today) <= t::form::BURNOUT_DAYS()).map(|x| u32::from(x.1)).sum())
            .unwrap_or(0);
        let tired = career.players.get(&p.id).is_some_and(|s| s.condition < 0.8);
        let jaded = career.training.players.get(&p.id).map(|pt| pt.jaded).unwrap_or(0.0);
        if !has(career, p.id, Kind::Burnout) {
            if mins >= t::form::BURNOUT_MINUTES() && tired {
                try_put(world, career, p, Kind::Burnout, 1.0, &format!("{mins} minutes in four weeks"), None, "burnout");
            } else if jaded >= 0.72 {
                try_put(world, career, p, Kind::Burnout, 0.9, "overworked in training and matches without a breather", None, "burnout-jaded");
            }
        }
    }
}

/// Captains and good man managers talk players out of their drops.
fn heal(world: &World, career: &mut Career) {
    let ours = career.club_id;
    let (cap, cap_lead) = super::captain_of(world, career, ours).map(|(a, b)| (Some(a), b)).unwrap_or((None, 0));
    let (mm, _) = if career.seat.manager { human_skills(career) } else { (50, 50) };
    let today = career.date;
    let mut cured: Vec<(Id, Kind, String)> = Vec::new();
    for (id, list) in career.pds.players.iter() {
        for s in list.iter().filter(|s| pds::def(s.kind).healable && !pds::def(s.kind).good) {
            let at_ours = world.player(*id).is_some_and(|p| p.club_id == Some(ours));
            let (lead, man) = if at_ours { (f32::from(cap_lead), f32::from(mm)) } else { (60.0, 55.0) };
            let chance = t::catalyst::HEAL_BASE() + t::catalyst::HEAL_CAPTAIN() * lead / 100.0 + t::catalyst::HEAL_MANAGER() * man / 100.0;
            let mut rng = Rng::new(career.seed).fork(&format!("pds-heal-{today}-{id}-{:?}", s.kind));
            if rng.chance(f64::from(chance)) {
                let who = if at_ours && cap.is_some_and(|c| c != *id) && lead >= man {
                    cap.and_then(|c| world.player(c)).map(|c| format!("{} had a word", c.person.last_name)).unwrap_or_else(|| "a word from the captain".into())
                } else if at_ours {
                    "your handling of him".into()
                } else {
                    "his team-mates helped".into()
                };
                cured.push((*id, s.kind, who));
            }
        }
    }
    for (id, k, why) in cured {
        clear(career, id, k, &why);
    }
}

use crate::rng::Rng;

/// A bad influence drags his friends down.
fn bad_influence(world: &World, career: &mut Career, squad: &[&Player]) {
    for p in squad {
        let c = &p.hidden.personality;
        if c.controversy < t::catalyst::BAD_CONTROVERSY() || c.professionalism == 0 || c.professionalism > t::catalyst::BAD_PRO() {
            continue;
        }
        for q in squad.iter().filter(|q| q.id != p.id) {
            let r = crate::talk::relations::get(world, career, Who::Player(q.id), Who::Player(p.id));
            if r.trust < 30 || has(career, q.id, Kind::ToxicInfluence) {
                continue;
            }
            let mut rng = career.rng(&format!("pds-bad-{}-{}", p.id, q.id));
            if rng.chance(f64::from(t::catalyst::BAD_SPREAD() * super::sens_of(world, q))) {
                put(world, career, q, Kind::ToxicInfluence, 1.0, &format!("spending his time with {}", p.person.last_name), None);
            }
        }
    }
}

/// State chains & escalation: unaddressed Frustrated drags mood toward
/// Unsettled/WantsOut; deeply unsettled unprofessional players can infect friends.
fn escalations(world: &World, career: &mut Career, squad: &[&Player]) {
    let today = career.date;
    for p in squad {
        let frust_days = career
            .pds
            .players
            .get(&p.id)
            .and_then(|v| v.iter().find(|s| s.kind == Kind::Frustrated))
            .map(|s| s.from.days_until(today));
        if let Some(days) = frust_days {
            if days >= 14 && days % 7 == 0 {
                career.talk.shift_mood(p.id, -8);
            }
        }
        let mood = i32::from(career.talk.mood(p.id));
        let c = &p.hidden.personality;
        if mood <= t::form::UNSETTLED_MOOD() && c.professionalism > 0 && c.professionalism <= 45 {
            for q in squad.iter().filter(|q| q.id != p.id) {
                if has(career, q.id, Kind::ToxicInfluence) {
                    continue;
                }
                let r = crate::talk::relations::get(world, career, Who::Player(q.id), Who::Player(p.id));
                if r.trust < 35 {
                    continue;
                }
                let mut rng = career.rng(&format!("pds-escalate-{}-{}", p.id, q.id));
                if rng.chance(f64::from(0.02 * super::sens_of(world, q))) {
                    put(world, career, q, Kind::ToxicInfluence, 0.9, &format!("dragged down by {}'s unhappiness", p.person.last_name), None);
                }
            }
        }
    }
}

fn phrase(kind: Kind) -> &'static str {
    match kind {
        Kind::Hungover => "was out late before the match",
        Kind::Distracted => "has his mind elsewhere",
        Kind::Homesick => "is really struggling to settle",
        Kind::FamilyWorries => "is worried sick about someone at home",
        Kind::Frustrated => "is fed up and it is affecting him",
        Kind::Feud => "has fallen out with a team-mate",
        Kind::WantsOut => "has his heart set on leaving",
        Kind::Unsettled => "is very unhappy here",
        Kind::ToxicInfluence => "is spending too much time with the wrong people",
        Kind::ContractYear => "is playing for a new contract",
        Kind::Burnout => "is running on empty",
        Kind::ProudFather => "is walking on air since the baby came",
        Kind::Scapegoat => "has taken the criticism hard",
        Kind::FearOfInjury => "is still holding back in challenges",
        Kind::Complacent => "is coasting through training",
        _ => "is not himself",
    }
}

/// Soft observation text (gives a diegetic training/biometric hint without
/// naming the exact hidden state).
fn soft_clue_text(kind: Kind) -> (&'static str, bool) {
    // Returns (clue text, true if medical/fitness staff spot it vs coaching staff).
    match kind {
        Kind::Hungover => ("Looked groggy and off the pace at morning weigh-in", true),
        Kind::Burnout => ("Biometrics look heavy — legs seem drained in training", true),
        Kind::FearOfInjury => ("Still pulling out of 50/50 contact drills in recovery", true),
        Kind::Distracted => ("Mind seemed miles away during today's tactical session", false),
        Kind::Homesick => ("Keeping to himself around the canteen and quiet after sessions", false),
        Kind::FamilyWorries => ("Constantly checking his phone between drills — looks worried", false),
        Kind::Feud => ("Cold body language around the dressing room; barely passing to one mate", false),
        Kind::Unsettled | Kind::WantsOut => ("Body language has dropped noticeably in training this week", false),
        Kind::ToxicInfluence => ("Been lingering with the wrong crowd and arriving late to drills", false),
        Kind::ContractYear => ("Putting in extra individual shifts after training lately", false),
        Kind::ProudFather => ("Hasn't stopped smiling around the training ground all week", false),
        Kind::Complacent => ("Looked half-switched-off in the rondo and pressing drills", false),
        Kind::Frustrated => ("Snapping into training tackles and muttering under his breath", false),
        _ => ("Seemed a little different from his usual self in training", false),
    }
}

fn medical_staff(world: &World, club: Id) -> Option<(String, &'static str, u8)> {
    use crate::model::StaffRole::*;
    world
        .club_staff(club)
        .filter(|s| matches!(s.role, HeadPhysio | Physio | FitnessCoach | SportsScientist | HeadOfSportsScience))
        .map(|s| {
            let score = s.attributes.medical.max(s.attributes.fitness);
            let role = match s.role {
                HeadPhysio | Physio => "Physio",
                FitnessCoach => "Fitness coach",
                _ => "Sports scientist",
            };
            (s.person.display_name(), role, score)
        })
        .max_by_key(|x| x.2)
}

fn people_staff(world: &World, club: Id) -> Option<(String, &'static str, u8)> {
    use crate::model::StaffRole::*;
    world
        .club_staff(club)
        .filter(|s| matches!(s.role, AssistantManager | Coach))
        .map(|s| {
            let score = ((u16::from(s.attributes.man_management) + u16::from(s.attributes.judging_ability) + u16::from(s.attributes.motivation)) / 3) as u8;
            let role = if s.role == AssistantManager { "Assistant manager" } else { "First-team coach" };
            (s.person.display_name(), role, score)
        })
        .max_by_key(|x| x.2)
}

/// 5-channel hidden state discovery:
/// 1) Trust/1-on-1 talks (handled in `visible` & `memory_state`),
/// 2) Captain & teammates (with best-mate cover-ups),
/// 3) Skill-gated Club Staff (Physio/Fitness & Assistant soft clues -> confirmation),
/// 4) Media / Back Page leaks (the 'too late' channel),
/// 5) Opposition scouting (`scout_opponent`).
fn finding_out(world: &World, career: &mut Career, squad: &[&Player]) {
    let today = career.date;
    let club = career.club_id;
    let cc = super::context::club_ctx(world, career, club);
    let med = medical_staff(world, club);
    let coach = people_staff(world, club);

    for p in squad {
        let mut hidden: Vec<Kind> = career.pds.players.get(&p.id).into_iter().flatten().filter(|s| !s.known).map(|s| s.kind).collect();
        let cc_hidden: Vec<Kind> = {
            super::context::standing_player(world, career, p, &cc)
                .into_iter()
                .filter(|s| !s.known && !career.pds.told.contains(&told_key(p.id, s.kind)))
                .map(|s| s.kind)
                .collect()
        };
        hidden.extend(cc_hidden);
        let Some(&kind) = hidden.first() else { continue };
        let mut rng = career.rng(&format!("pds-tell-{}", p.id));

        // Channel 2: Captain & teammates (respecting cover-ups when a best mate is more loyal to the player).
        let cap_id = cc.captain.filter(|&cid| cid != p.id);
        let mut teller: Option<(&Player, i8, bool)> = None; // (player, trust_in_user, is_captain)
        let mut best_score = i32::MIN;
        for q in squad.iter().filter(|q| q.id != p.id) {
            let mate_trust = crate::talk::relations::get(world, career, Who::Player(q.id), Who::Player(p.id)).trust;
            let is_cap = cap_id == Some(q.id);
            if mate_trust < 30 && !is_cap {
                continue;
            }
            let user_trust = crate::talk::relations::get(world, career, Who::Player(q.id), Who::User).trust;
            // Cover-up check: a close mate who trusts the player much more than the manager stays quiet.
            let covers = !is_cap && i32::from(mate_trust) >= t::reveal::COVERUP_TRUST() && i32::from(user_trust) < i32::from(mate_trust) - 10;
            if covers {
                continue;
            }
            let score = i32::from(user_trust) + if is_cap { 25 } else { 0 };
            if score > best_score {
                best_score = score;
                teller = Some((q, user_trust, is_cap));
            }
        }
        if let Some((q, user_trust, is_cap)) = teller {
            let w = (f32::from(user_trust.max(0)) / 100.0).max(if is_cap { 0.35 } else { 0.15 });
            if rng.chance(f64::from(t::reveal::TOLD() * w)) {
                let from = q.person.display_name();
                let who = if is_cap { format!("Captain {}", q.person.first_name) } else { q.person.first_name.clone() };
                let text = format!("{who} came to see you: \"{} {}. Thought you should know.\"", p.person.first_name, phrase(kind));
                career.message(&from, &format!("A word about {}", p.person.last_name), text);
                reveal_any(career, p.id, kind, &format!("{who} told you"));
                continue;
            }
        }

        // Channel 3: Club Staff — soft clues first, then confirmation if skilled enough.
        let (clue_str, is_phys) = soft_clue_text(kind);
        let staff_opt = if is_phys { med.as_ref().or(coach.as_ref()) } else { coach.as_ref() };
        if let Some((sname, srole, skill)) = staff_opt {
            let skill_f = (f32::from(*skill) / 100.0).clamp(0.25, 1.0);
            let already_clued = career.pds.clues.get(&p.id).is_some_and(|v| v.iter().any(|c| c.kind == kind));
            if !already_clued {
                if *skill >= 45 && rng.chance(f64::from(t::reveal::STAFF_CLUE() * skill_f)) {
                    career.pds.clues.entry(p.id).or_default().push(SoftClue {
                        d: today,
                        by: sname.clone(),
                        role: (*srole).to_string(),
                        text: clue_str.to_string(),
                        kind,
                    });
                    continue;
                }
            } else if *skill >= 60 && rng.chance(f64::from(t::reveal::STAFF_CONFIRM() * skill_f)) {
                let text = format!("{sname} ({srole}) followed up: \"I kept an eye on {} — he {}.\"", p.person.first_name, phrase(kind));
                career.message(sname, &format!("Follow-up on {}", p.person.last_name), text);
                reveal_any(career, p.id, kind, &format!("{sname} spotted it"));
                continue;
            }
        }

        // Channel 4: Media / Back Page leaks when internal channels miss it.
        let newsworthy = matches!(kind, Kind::Hungover | Kind::WantsOut | Kind::Feud | Kind::Homesick | Kind::Distracted | Kind::ToxicInfluence);
        if newsworthy && rng.chance(f64::from(t::reveal::REPORTER())) {
            let text = format!("{} {}, sources close to the club say.", p.person.display_name(), phrase(kind));
            crate::career::news::press(world, career, "The Back Page", &text, vec![club], vec![p.id]);
            reveal_any(career, p.id, kind, "a reporter broke the story");
        }
    }
}

/// Channel 5: Opposition scouting uncovers hidden opponent PDS states before
/// a match, gated by the club's scouts/analysts. Returns newly uncovered lines.
pub fn scout_opponent(world: &World, career: &mut Career, opp_club: Id) -> Vec<(Id, String, Kind)> {
    use crate::model::StaffRole::*;
    if career.pds.off || !career.seat.at_club() || opp_club == career.club_id {
        return Vec::new();
    }
    let scout = world
        .club_staff(career.club_id)
        .filter(|s| matches!(s.role, ChiefScout | Scout | HeadPerformanceAnalyst | Analyst))
        .map(|s| {
            let q = (f32::from(s.attributes.judging_ability) * 0.6 + f32::from(s.attributes.tactical) * 0.4).round();
            (s.person.display_name(), q)
        })
        .max_by(|a, b| a.1.total_cmp(&b.1));
    let Some((scout_name, quality)) = scout else { return Vec::new() };
    if quality < t::reveal::SCOUT_MIN_QUALITY() {
        return Vec::new();
    }
    let chance = ((quality - 40.0) / 100.0).clamp(0.15, 0.72);
    let cc = super::context::club_ctx(world, career, opp_club);
    let mut found = Vec::new();
    for p in world.squad(opp_club).filter(|p| p.squad == SquadRole::Senior) {
        let mut hidden: Vec<Kind> = career
            .pds
            .players
            .get(&p.id)
            .into_iter()
            .flatten()
            .filter(|s| !s.known && pds::def(s.kind).vis != Vis::Public)
            .map(|s| s.kind)
            .collect();
        hidden.extend(
            super::context::standing_player(world, career, p, &cc)
                .into_iter()
                .filter(|s| !s.known && pds::def(s.kind).vis != Vis::Public)
                .map(|s| s.kind),
        );
        for k in hidden {
            let key = told_key(p.id, k);
            if career.pds.scouted.contains(&key) {
                continue;
            }
            let mut rng = career.rng(&format!("pds-scout-{opp_club}-{}-{k:?}", p.id));
            if rng.chance(f64::from(chance)) {
                career.pds.scouted.insert(key);
                found.push((p.id, p.person.display_name(), k));
            }
        }
    }
    if !found.is_empty() {
        let opp_name = world.club(opp_club).map(|c| c.short_name.clone()).unwrap_or_else(|| "the opponent".into());
        let bullets: Vec<String> = found.iter().map(|(_, n, k)| format!("{n} ({})", pds::def(*k).name.to_lowercase())).collect();
        career.message(
            &scout_name,
            &format!("Opposition intel: {opp_name}"),
            format!("Pre-match scouting on {opp_name} picked up dressing-room intel: {}.", bullets.join(", ")),
        );
    }
    found
}

fn reveal_any(career: &mut Career, player: Id, kind: Kind, how: &str) {
    if let Some(list) = career.pds.players.get_mut(&player) {
        if let Some(s) = list.iter_mut().find(|s| s.kind == kind) {
            s.known = true;
        }
    }
    career.pds.told.insert(told_key(player, kind));
    clear_clues_for(career, player, kind);
    let today = career.date;
    match career.pds.log.iter_mut().rev().find(|e| e.who == Holder::Player(player) && e.kind == kind && e.on) {
        Some(e) => {
            e.known = true;
            e.how = Some(how.into());
        }
        None => {
            career.pds.log.push(LogEntry { d: today, who: Holder::Player(player), kind, on: true, cause: String::new(), known: true, how: Some(how.into()) })
        }
    }
}

/// Standing states come and go with the situation: log the changes at the
/// human club, and notice a homesick player settling.
fn standing_changes(world: &World, career: &mut Career, squad: &[&Player]) {
    let club = career.club_id;
    let cc = super::context::club_ctx(world, career, club);
    let mut now: Vec<(String, Holder, Vec<Tagged>)> = Vec::new();
    for p in squad {
        now.push((format!("p{}", p.id), Holder::Player(p.id), super::context::standing_player(world, career, p, &cc)));
    }
    now.push((format!("t{club}"), Holder::Team(club), super::context::standing_team(world, career, club)));
    let homesick_now: std::collections::BTreeSet<Id> = now
        .iter()
        .filter_map(|(_, h, v)| matches!(h, Holder::Player(_)).then_some((h, v)))
        .filter(|(_, v)| v.iter().any(|x| x.kind == Kind::Homesick))
        .filter_map(|(h, _)| if let Holder::Player(id) = h { Some(*id) } else { None })
        .collect();
    for (key, who, tags) in now {
        let kinds: Vec<Kind> = tags.iter().map(|x| x.kind).collect();
        let before = career.pds.standing_seen.get(&key).cloned();
        if let Some(before) = &before {
            for x in &tags {
                if !before.contains(&x.kind) {
                    let known = x.known || matches!(who, Holder::Player(id) if career.pds.told.contains(&told_key(id, x.kind)));
                    log(career, who, x.kind, true, &x.cause, known);
                }
            }
            for k in before {
                if !kinds.contains(k) {
                    log(career, who, *k, false, "the situation changed", pds::def(*k).vis == Vis::Public);
                }
            }
        }
        career.pds.standing_seen.insert(key, kinds);
    }
    let settled: Vec<Id> = career.pds.homesick.difference(&homesick_now).copied().collect();
    for id in settled {
        if let Some(p) = squad.iter().find(|p| p.id == id).copied() {
            put(world, career, p, Kind::SettledIn, 1.0, "feels at home now", None);
        }
    }
    career.pds.homesick = homesick_now;
    career.pds.standing_seen.retain(|k, _| k.starts_with('t') || squad.iter().any(|p| format!("p{}", p.id) == *k));
}

/// New managers get a bounce; the human player a honeymoon.
fn new_managers(world: &World, career: &mut Career) {
    let mut seen: BTreeMap<Id, Id> = BTreeMap::new();
    for s in world.staff.iter().filter(|s| s.role == crate::model::StaffRole::Manager) {
        if let Some(c) = s.club_id {
            seen.insert(c, s.id);
        }
    }
    let first = career.pds.managers.is_empty();
    if !first {
        let changed: Vec<Id> = seen.iter().filter(|(c, m)| career.pds.managers.get(c).is_some_and(|old| old != *m)).map(|(c, _)| *c).collect();
        for c in changed {
            if tracked(world, career, c) {
                put_team(career, c, Kind::NewManagerBounce, 1.0, "a new manager");
            }
        }
    }
    career.pds.managers = seen;
    if first && career.seat.manager {
        let fresh = career.profile.started.is_none_or(|d| d.days_until(career.date) <= 14);
        if fresh {
            put_manager(career, Kind::Honeymoon, "new in the job");
        }
    }
}

/// Random living-world events for high-reputation NPCs and clubs (active leagues
/// and top clubs worldwide): tactical clashes, dressing-room friction, transfer
/// speculation, media spotlights and star-player purple patches.
fn high_rep_world_events(world: &World, career: &mut Career) {
    let mut rng = career.rng(&format!("highrep-{}", career.date.to_days()));
    if !rng.chance(0.28) {
        return;
    }
    let clubs: Vec<&crate::model::Club> = world
        .clubs
        .iter()
        .filter(|c| c.id != career.club_id && (c.reputation >= 72 || (tracked(world, career, c.id) && c.reputation >= 62)))
        .collect();
    if clubs.is_empty() {
        return;
    }
    let club = clubs[rng.range_u32(0, clubs.len() as u32 - 1) as usize];
    let stars: Vec<&Player> = world
        .squad(club.id)
        .filter(|p| p.squad == SquadRole::Senior && (p.ability >= 76 || p.hidden.personality.ambition >= 75))
        .collect();
    if stars.is_empty() {
        return;
    }
    let p = stars[rng.range_u32(0, stars.len() as u32 - 1) as usize];
    let name = p.person.full_name();
    let cname = &club.name;
    let mgr = world
        .club_staff(club.id)
        .find(|s| s.role == crate::model::StaffRole::Manager)
        .map(|s| s.person.full_name())
        .unwrap_or_else(|| format!("{cname} boss"));
    let roll = rng.range_u32(0, 5);
    match roll {
        0 => {
            // Training-ground tactical clash (free will & ambition)
            put(world, career, p, Kind::Frustrated, 1.0, "training-ground clash over tactics", None);
            career.talk.shift_mood(p.id, -8);
            crate::career::news::press(
                world,
                career,
                "Training-ground row",
                &format!("Reports from {cname} suggest {name} and {mgr} exchanged sharp words during training over tactical instructions."),
                vec![club.id],
                vec![p.id],
            );
        }
        1 => {
            // Media spotlight / high-profile praise
            put(world, career, p, Kind::MediaDarling, 1.0, "glowing national media profile", None);
            career.talk.shift_mood(p.id, 6);
            crate::career::news::press(
                world,
                career,
                "Star in the spotlight",
                &format!("National columnists have singled out {cname}'s {name} as one of the division's standout performers."),
                vec![club.id],
                vec![p.id],
            );
        }
        2 => {
            // Transfer rumours unsettling a high-rep star
            put(world, career, p, Kind::Distracted, 1.0, "transfer speculation in the papers", None);
            career.talk.shift_mood(p.id, -5);
            crate::career::news::press(
                world,
                career,
                "Transfer rumours swirl",
                &format!("{name}'s representatives have refused to rule out a future move away from {cname}, sparking fresh speculation."),
                vec![club.id],
                vec![p.id],
            );
        }
        3 => {
            // Star answers critics with a point to prove
            put(world, career, p, Kind::PointToProve, 1.0, "fired up after pundit criticism", None);
            career.talk.shift_mood(p.id, 4);
            crate::career::news::press(
                world,
                career,
                "Point to prove",
                &format!("{name} brushed off televised criticism this week, insisting his displays for {cname} will do the talking."),
                vec![club.id],
                vec![p.id],
            );
        }
        4 => {
            // Complacency at a big club
            put(world, career, p, Kind::Complacent, 1.0, "comfortable at a big club", None);
            crate::career::news::press(
                world,
                career,
                "Questions over intensity",
                &format!("Pundits have questioned whether {cname} and key figures like {name} have lost an edge in recent sessions."),
                vec![club.id],
                vec![p.id],
            );
        }
        _ => {
            // Inspired training display lifts squad belief
            put(world, career, p, Kind::Inspired, 1.0, "electric week on the training pitch", None);
            career.talk.shift_mood(p.id, 8);
            crate::career::news::press(
                world,
                career,
                "Setting the standard",
                &format!("Sources at {cname} say {name} has been setting a relentless pace in training ahead of the next fixture."),
                vec![club.id],
                vec![p.id],
            );
        }
    }
}
