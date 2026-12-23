//! The weekly round: costs of scouts on the road, focuses that run in the
//! background, partner picks, the recruitment meeting (or the head of
//! recruitment acting alone), trips in person, trials, references, the
//! schools network and judging old calls.

use crate::model::{Id, Player, Position, World};
use crate::rng::{hash_str, Rng};

use super::network::{self, Philosophy};
use super::tune::{club, deep, meet, money};
use super::{
    head, head_name, level, nation_of, opinion, people, recruit, tier, Career, Decision, Meeting, MeetingItem, Rec, RecruitFocus, SchoolFind, Tag, Trial,
    Watch, Watcher,
};

/// Daily: the parts of the round that fall on this day.
pub fn daily(world: &mut World, career: &mut Career) {
    let today = career.date;
    if today.weekday() == 0 {
        weekly(world, career);
    }
    if u32::from(today.weekday()) == meet::DAY() {
        hold_meeting(world, career);
    }
    if today.day == 1 {
        monthly(world, career);
    }
    trials(world, career);
    references(world, career);
    // Watches whose match came and went without him (dropped, injured).
    let mut missed = Vec::new();
    for w in career.scouting.watches.iter_mut().filter(|w| !w.done && w.date < today) {
        w.done = true;
        w.outcome = "He did not play, so there was nothing to see.".into();
        missed.push(w.player);
    }
    for id in missed {
        let name = world.player(id).map(|p| p.person.full_name()).unwrap_or_default();
        career.message(&head_name(world, career), "Wasted trip", format!("{name} did not play, so the trip to watch him told us nothing."));
    }
    career.scouting.stuck.retain(|_, d| *d >= today);
}

fn weekly(world: &mut World, career: &mut Career) {
    let club_id = career.club_id;
    let home = super::home_nation(world, career);
    let abroad_ok = network::abroad_allowed(career);
    let multi_nation = world.league_nations().len() > 1;
    // Scouts on the road cost money: more abroad. Paused, stuck, and one-off match scouts are skipped.
    let mut worked: Vec<String> = Vec::new();
    let mut cost = 0;
    let week = money::WEEK_HOME()[tier(world, career)];
    for a in &career.recruit.assignments {
        if matches!(a.focus, recruit::Focus::Match { .. }) || career.scouting.stuck.contains_key(&a.scout_id) {
            continue;
        }
        let nations = focus_nations(world, &a.focus);
        let explicit_abroad = nations.iter().any(|n| *n != home && !n.is_empty());
        if !abroad_ok && explicit_abroad {
            continue;
        }
        let bill_abroad = explicit_abroad || (abroad_ok && multi_nation && matches!(a.focus, recruit::Focus::Everywhere));
        cost += if bill_abroad { (week as f64 * money::ABROAD()) as i64 } else { week };
        worked.extend(nations);
        if let recruit::Focus::Region { name } = &a.focus {
            worked.push(format!("{home}/{name}"));
        }
    }
    network::spend(world, career, "Scouts on the road", cost);
    network::weekly(world, career, &worked);
    discover_unloaded_nations(world, career);
    run_focuses(world, career);
    if career.scouting.delegate {
        delegate_assignments(world, career);
    }
    people::judge_calls(world, career);
    let _ = club_id;
}

/// On-demand prospect discovery for scouts sent to nations that have no
/// generated clubs in the save (U2.6). Generates a bounded number of fresh
/// 16-21yo free-agent / amateur prospects on the fly.
fn discover_unloaded_nations(world: &mut World, career: &mut Career) {
    let today = career.date;
    let home = super::home_nation(world, career);
    let abroad_ok = network::abroad_allowed(career);
    let assignments: Vec<(Id, String, Option<Position>)> = career
        .recruit
        .assignments
        .iter()
        .filter(|a| !career.scouting.stuck.contains_key(&a.scout_id))
        .filter_map(|a| match &a.focus {
            recruit::Focus::Nation { code } if (abroad_ok || *code == home) && !world.clubs.iter().any(|c| c.nation == *code) => {
                Some((a.scout_id, code.clone(), a.brief.position))
            }
            _ => None,
        })
        .collect();
    if assignments.is_empty() {
        return;
    }
    let club_tier = tier(world, career);
    for (scout_id, code, wanted_pos) in assignments {
        // Anti-bloat guardrail: cap unattached prospects per unloaded nation.
        let existing = world.players.iter().filter(|p| p.club_id.is_none() && p.person.nationality == code).count();
        if existing >= 8 {
            continue;
        }
        let Some(scout) = world.staff.iter().find(|s| s.id == scout_id).cloned() else { continue };
        let mut rng = Rng::new(career.seed ^ hash_str(&format!("discover-{today}-{scout_id}-{code}")));
        let jp = f64::from(scout.attributes.judging_potential) / 100.0;
        let adapt = f64::from(scout.personality.adaptability.max(1)) / 100.0;
        let chance = (0.16 + 0.18 * jp + 0.10 * adapt).clamp(0.15, 0.48);
        if !rng.chance(chance) {
            continue;
        }
        // Pick name from existing players of that nationality if any, otherwise from the world pool,
        // filtering out club names or youth-team tags (e.g. `CityU1`, `SaprissaU19-6`).
        let pool: Vec<&Player> = world.players.iter().filter(|p| p.person.nationality == code).collect();
        let fallback_pool: Vec<&Player> = if pool.is_empty() { world.players.iter().collect() } else { pool };
        if fallback_pool.is_empty() {
            continue;
        }
        let clean_first: Vec<&str> = fallback_pool
            .iter()
            .map(|p| p.person.first_name.trim())
            .filter(|s| crate::tidy::valid_person_name_part(s))
            .collect();
        let clean_last: Vec<&str> = fallback_pool
            .iter()
            .map(|p| p.person.last_name.trim())
            .filter(|s| crate::tidy::valid_person_name_part(s))
            .collect();
        let first = if !clean_first.is_empty() {
            (*rng.pick(&clean_first)).to_string()
        } else {
            rng.pick(&fallback_pool).person.first_name.clone()
        };
        let last = if !clean_last.is_empty() {
            (*rng.pick(&clean_last)).to_string()
        } else {
            rng.pick(&fallback_pool).person.last_name.clone()
        };
        let pos = wanted_pos.unwrap_or_else(|| {
            *rng.pick(&[
                Position::GK,
                Position::CB,
                Position::LB,
                Position::RB,
                Position::DM,
                Position::CM,
                Position::AM,
                Position::LW,
                Position::RW,
                Position::ST,
            ])
        });
        let age = rng.range_u32(16, 21);
        let birth = crate::date::Date::new(today.year - age as i32, rng.range_u32(1, 12) as u8, rng.range_u32(1, 28) as u8);
        let base_target = [56.0, 50.0, 45.0, 40.0, 35.0][club_tier.min(4)] + rng.normal(0.0, 5.5);
        let attributes = crate::worldgen::players::attributes_for(&mut rng, pos, base_target.clamp(28.0, 70.0), age);
        let ability = crate::worldgen::ability_for(pos, &attributes);
        let pot_boost = rng.normal(12.0 + jp * 6.0, 5.5).clamp(4.0, 26.0);
        let potential = crate::worldgen::players::compress_potential(ability, f64::from(ability) + pot_boost);
        let next_id = world.players.iter().map(|p| p.id).max().unwrap_or(0) + 1;
        let curve = [
            crate::model::DevelopmentCurve::EarlyBloomer,
            crate::model::DevelopmentCurve::Standard,
            crate::model::DevelopmentCurve::LateBloomer,
            crate::model::DevelopmentCurve::Longevity,
        ][rng.weighted_index(&[0.20, 0.45, 0.25, 0.10])];
        let trait_ = |rng: &mut Rng, mean: f64| rng.normal(mean, 18.0).round().clamp(1.0, 100.0) as u8;
        let mut appearance = rng.pick(&fallback_pool).appearance.clone();
        appearance.face_seed = rng.next_u64();
        let mut player = Player {
            id: next_id,
            person: crate::model::Person {
                first_name: first,
                last_name: last,
                birth_date: birth,
                nationality: code.clone(),
                aliases: Vec::new(),
                identity: Default::default(),
            },
            club_id: None,
            squad: crate::model::SquadRole::Senior,
            position: pos,
            other_positions: Vec::new(),
            foot: crate::model::Foot::Right,
            ability,
            attributes,
            hidden: crate::model::HiddenTraits {
                potential,
                consistency: trait_(&mut rng, 55.0),
                injury_proneness: trait_(&mut rng, 35.0),
                development_curve: curve,
                personality: crate::model::Personality {
                    professionalism: trait_(&mut rng, 58.0),
                    ambition: trait_(&mut rng, 60.0),
                    temperament: trait_(&mut rng, 55.0),
                    loyalty: trait_(&mut rng, 50.0),
                    ..Default::default()
                },
                ..Default::default()
            },
            appearance,
            contract: None,
            agent_id: None,
            value: 0,
            loan: None,
            left_foot: 0,
            right_foot: 0,
            familiarity: Default::default(),
            traits: Vec::new(),
            reputation: Default::default(),
            caps: 0,
            languages: Vec::new(),
            record: Default::default(),
        };
        crate::attrs::fill_new_player(&mut player, &rng.fork("attrs"), (club_tier + 1) as u8, None, age);
        player.value = crate::worldgen::market_value_with_rep(&player, age, None);
        crate::database::fill_dna(&mut player.appearance, age, true);
        let pname = player.person.full_name();
        let nation_name = world.nation_name(&code);
        let p_clone = player.clone();
        world.players.push(player);
        let know = career.recruit.knowledge.entry(next_id).or_insert(0);
        *know = (*know).max(45);
        opinion::form(world, career, Some(scout_id), &p_clone, false, &[]);
        career.message(
            &scout.person.full_name(),
            &format!("Prospect discovered in {nation_name}"),
            format!(
                "While scouting {nation_name}, I spotted {pname} ({age}, {pos:?}), an unattached prospect who could develop well. A first report is on your scouting desk."
            ),
        );
    }
}

/// The nations an assignment covers.
pub fn focus_nations(world: &World, f: &recruit::Focus) -> Vec<String> {
    match f {
        recruit::Focus::Competition { id } => world.competition(*id).map(|c| vec![c.nation.clone()]).unwrap_or_default(),
        recruit::Focus::Club { id } => world.club(*id).map(|c| vec![c.nation.clone()]).unwrap_or_default(),
        recruit::Focus::Nation { code } => vec![code.clone()],
        recruit::Focus::Region { .. } | recruit::Focus::FreeAgents | recruit::Focus::Youth | recruit::Focus::Everywhere => vec![],
        recruit::Focus::Match { .. } => vec![],
        recruit::Focus::Tournament { nation, .. } => nation.clone().map(|n| vec![n]).unwrap_or_default(),
    }
}

// ------------------------------------------------------------- focuses

fn focus_fits(world: &World, career: &Career, f: &RecruitFocus, p: &Player) -> bool {
    let age = world.age(&p.person) as u8;
    let value = (p.value as f64 * career.market.inflation) as i64;
    f.position.is_none_or(|pos| p.position == pos || p.other_positions.contains(&pos))
        && f.min_age.is_none_or(|a| age >= a)
        && f.max_age.is_none_or(|a| age <= a)
        && f.max_fee.is_none_or(|v| p.club_id.is_none() || value <= v)
        && f.max_wage.is_none_or(|w| p.contract.as_ref().is_none_or(|c| c.wage_weekly <= w))
        && f.nation.as_ref().is_none_or(|n| n.is_empty() || nation_of(world, p) == *n)
        && f.foot.is_none_or(|ft| p.foot == ft || p.foot == crate::model::Foot::Both)
}

fn stars_ok(f: &RecruitFocus, now: u8, later: u8) -> bool {
    match (f.min_now, f.min_later) {
        (None, None) => true,
        (a, b) => a.is_some_and(|a| now >= a) || b.is_some_and(|b| later >= b),
    }
}

/// Each active focus: the network checks a couple of fitting players in
/// areas it knows, and the list of matches is refreshed.
pub fn run_focuses(world: &World, career: &mut Career) {
    let club = career.club_id;
    let today = career.date;
    let home = super::home_nation(world, career);
    let abroad_ok = network::abroad_allowed(career);
    let has_scouts = world.club_staff(club).any(|s| people::is_scout(s));
    let (more, deeper) = career.scouting.philosophy.work();
    let watcher = head(world, career).map(|(id, _)| id).filter(|id| world.staff.iter().any(|s| s.id == *id && people::is_scout(s)));
    let focuses = career.scouting.focuses.clone();
    for f in focuses.iter().filter(|f| f.active) {
        if has_scouts {
            let mut rng = Rng::new(career.seed ^ hash_str(&format!("focus-{}-{today}", f.id)));
            let mut pool: Vec<&Player> = world
                .players
                .iter()
                .filter(|p| p.club_id != Some(club) && !career.scouting.ignored.contains(&p.id))
                .filter(|p| abroad_ok || nation_of(world, p) == home)
                .filter(|p| focus_fits(world, career, f, p))
                .filter(|p| super::area_base(world, career, p) >= 8 || (p.club_id.is_none() && p.person.nationality == home))
                .filter(|p| recruit::knowledge(world, career, p) < 90)
                .collect();
            rng.shuffle(&mut pool);
            // The ones that look best on paper first, with some chance.
            // Draw each player's luck once: a random sort key breaks the sort's ordering rules.
            let mut keyed: Vec<(u16, Id, &Player)> =
                pool.iter().map(|p| ((u16::from(p.ability) + u16::from(p.hidden.potential) / 2 + rng.range_u32(0, 12) as u16) / 6, p.id, *p)).collect();
            keyed.sort_by_key(|(k, id, _)| (std::cmp::Reverse(*k), *id));
            let pool: Vec<&Player> = keyed.into_iter().map(|(_, _, p)| p).collect();
            let n = ((meet::FOCUS_WATCH() as f64) * more).round().max(1.0) as usize;
            let gain = ((f64::from(meet::FOCUS_GAIN()) * deeper).round() as u8).max(1);
            let picked: Vec<Player> = pool.into_iter().take(n).cloned().collect();
            for p in &picked {
                recruit::learn(career, p.id, gain);
                opinion::form(world, career, watcher, p, false, &[Tag::Focus]);
                recruit::put_report(career, p.id, watcher.and_then(|w| world.staff.iter().find(|s| s.id == w)).map(|s| (s.id, s.person.full_name())), None);
            }
        }
        // Refresh the list from what the club knows.
        let mut found: Vec<(Id, u8, u8)> = career
            .scouting
            .opinions
            .iter()
            .filter(|o| !career.scouting.ignored.contains(&o.player))
            .filter_map(|o| world.player(o.player).map(|p| (o, p)))
            .filter(|(_, p)| p.club_id != Some(club) && focus_fits(world, career, f, p))
            .filter_map(|(o, _)| opinion::headline(career, o.player).map(|h| (o.player, h.now, h.later)))
            .filter(|(_, now, later)| stars_ok(f, *now, *later))
            .collect();
        found.sort_by(|a, b| (b.1 + b.2).cmp(&(a.1 + a.2)).then(a.0.cmp(&b.0)));
        found.dedup_by_key(|x| x.0);
        found.truncate(meet::FOCUS_LIST());
        if let Some(x) = career.scouting.focuses.iter_mut().find(|x| x.id == f.id) {
            for (id, _, _) in &found {
                if !x.found.contains(id) && !x.fresh.contains(id) {
                    x.fresh.push(*id);
                }
            }
            x.found = found.into_iter().map(|(id, _, _)| id).collect();
            x.fresh.retain(|id| x.found.contains(id));
        }
    }
}

#[derive(Debug, Clone, serde::Deserialize)]
pub struct FocusInput {
    #[serde(default)]
    pub id: Option<u32>,
    pub name: String,
    pub position: Option<Position>,
    pub min_age: Option<u8>,
    pub max_age: Option<u8>,
    pub max_fee: Option<i64>,
    pub max_wage: Option<i64>,
    pub min_now: Option<u8>,
    pub min_later: Option<u8>,
    pub nation: Option<String>,
    pub foot: Option<crate::model::Foot>,
}

pub fn save_focus(world: &World, career: &mut Career, f: FocusInput) -> Result<u32, String> {
    super::can_act(career)?;
    let name = f.name.trim().to_string();
    if name.is_empty() {
        return Err("Give the focus a name.".into());
    }
    if let (Some(a), Some(b)) = (f.min_age, f.max_age) {
        if a > b {
            return Err("The youngest age is above the oldest.".into());
        }
    }
    let id = match f.id {
        Some(id) => {
            let x = career.scouting.focuses.iter_mut().find(|x| x.id == id).ok_or("no such focus")?;
            x.name = name;
            x.position = f.position;
            x.min_age = f.min_age;
            x.max_age = f.max_age;
            x.max_fee = f.max_fee;
            x.max_wage = f.max_wage;
            x.min_now = f.min_now;
            x.min_later = f.min_later;
            x.nation = f.nation;
            x.foot = f.foot;
            x.found.clear();
            x.fresh.clear();
            id
        }
        None => {
            if career.scouting.focuses.len() >= meet::MAX_FOCUSES() {
                return Err(format!("The department can run {} focuses at once. Delete one first.", meet::MAX_FOCUSES()));
            }
            let id = super::next_id(career);
            career.scouting.focuses.push(RecruitFocus {
                id,
                name,
                position: f.position,
                min_age: f.min_age,
                max_age: f.max_age,
                max_fee: f.max_fee,
                max_wage: f.max_wage,
                min_now: f.min_now,
                min_later: f.min_later,
                nation: f.nation,
                foot: f.foot,
                active: true,
                created: career.date,
                found: vec![],
                fresh: vec![],
            });
            id
        }
    };
    // Fill the list straight away from what the club already knows.
    refresh_list(world, career, id);
    Ok(id)
}

/// Rebuilds one focus's list from known players, without scouting anyone.
fn refresh_list(world: &World, career: &mut Career, id: u32) {
    let Some(f) = career.scouting.focuses.iter().find(|x| x.id == id).cloned() else { return };
    let club = career.club_id;
    let mut found: Vec<(Id, u8, u8)> = career
        .scouting
        .opinions
        .iter()
        .filter_map(|o| world.player(o.player))
        .filter(|p| p.club_id != Some(club) && !career.scouting.ignored.contains(&p.id) && focus_fits(world, career, &f, p))
        .filter_map(|p| opinion::headline(career, p.id).map(|h| (p.id, h.now, h.later)))
        .filter(|(_, n, l)| stars_ok(&f, *n, *l))
        .collect();
    found.sort_by(|a, b| (b.1 + b.2).cmp(&(a.1 + a.2)).then(a.0.cmp(&b.0)));
    found.dedup_by_key(|x| x.0);
    found.truncate(meet::FOCUS_LIST());
    if let Some(x) = career.scouting.focuses.iter_mut().find(|x| x.id == id) {
        x.found = found.into_iter().map(|(i, _, _)| i).collect();
    }
}

pub fn toggle_focus(career: &mut Career, id: u32) -> Result<(), String> {
    super::can_act(career)?;
    let f = career.scouting.focuses.iter_mut().find(|x| x.id == id).ok_or("no such focus")?;
    f.active = !f.active;
    Ok(())
}

pub fn delete_focus(career: &mut Career, id: u32) -> Result<(), String> {
    super::can_act(career)?;
    let before = career.scouting.focuses.len();
    career.scouting.focuses.retain(|x| x.id != id);
    if before == career.scouting.focuses.len() {
        return Err("no such focus".into());
    }
    Ok(())
}

pub fn focus_seen(career: &mut Career, id: u32) {
    if let Some(f) = career.scouting.focuses.iter_mut().find(|x| x.id == id) {
        f.fresh.clear();
    }
}

// --------------------------------------------------------- the meeting

/// The best new finds of the week that nobody has decided on.
fn candidates(world: &World, career: &Career) -> Vec<(Id, i32)> {
    let club = career.club_id;
    let since = career.date.add_days(-8);
    let philosophy = career.scouting.philosophy;
    let lvl = level(world, career);
    let decided: Vec<Id> = career.scouting.meeting.iter().flat_map(|m| m.items.iter().filter(|i| i.decision.is_some()).map(|i| i.player)).collect();
    let mut v: Vec<(Id, i32)> = career
        .scouting
        .opinions
        .iter()
        .filter(|o| o.date >= since && o.rec != Rec::Avoid)
        .filter(|o| !career.scouting.ignored.contains(&o.player) && !career.market.shortlist.contains(&o.player) && !decided.contains(&o.player))
        .filter_map(|o| world.player(o.player).map(|p| (o, p)))
        .filter(|(_, p)| p.club_id != Some(club))
        .map(|(o, p)| {
            let age = world.age(&p.person) as i32;
            let rec = match o.rec {
                Rec::Sign => 30,
                Rec::Consider => 18,
                Rec::Monitor => 10,
                Rec::Avoid => 0,
            };
            let mut score = rec + i32::from(o.now) * 3 + i32::from(o.later) * 2 + i32::from(o.confidence) / 10;
            match philosophy {
                Philosophy::Youth if age <= 21 => score += 12,
                Philosophy::Youth => score += i32::from(o.later) * 2 - 8,
                Philosophy::Bargain => {
                    let cheap = p.club_id.is_none()
                        || p.contract.as_ref().is_some_and(|c| career.date.days_until(c.expires) < 200)
                        || (p.value as f64) < lvl * 40_000.0;
                    if cheap {
                        score += 12;
                    }
                }
                Philosophy::Data => score += i32::from(o.confidence) / 8,
                _ => {}
            }
            (o.player, score)
        })
        .collect();
    v.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    v.dedup_by_key(|x| x.0);
    v
}

fn pitch_for(world: &World, career: &Career, id: Id) -> String {
    let Some(p) = world.player(id) else { return String::new() };
    let Some(o) = opinion::headline(career, id) else { return String::new() };
    let pos = crate::talk::position_word(p.position);
    let club = p.club_id.and_then(|c| world.club(c)).map(|c| c.name.clone()).unwrap_or_else(|| "no club".into());
    format!("{}, {} {pos} at {club}. {} says: {}", p.person.full_name(), world.age(&p.person), o.by, o.note)
}

/// Builds this week's meeting. A delegated head of recruitment acts on it.
pub fn hold_meeting(world: &World, career: &mut Career) {
    if !career.seat.trades() {
        return;
    }
    // Last week's meeting goes into the minutes.
    if let Some(m) = career.scouting.meeting.take() {
        let done: Vec<String> = m
            .items
            .iter()
            .filter_map(|i| {
                i.decision.map(|d| format!("{}: {}", world.player(i.player).map(|p| p.person.full_name()).unwrap_or_default(), d.label().to_lowercase()))
            })
            .collect();
        let line = if done.is_empty() { "No decisions taken.".to_string() } else { done.join("; ") };
        career.scouting.minutes.push((m.date, if m.summary.is_empty() { line } else { m.summary }));
        if career.scouting.minutes.len() > 20 {
            career.scouting.minutes.remove(0);
        }
    }
    let picks: Vec<Id> = candidates(world, career).into_iter().take(meet::ITEMS()).map(|(id, _)| id).collect();
    if picks.is_empty() {
        return;
    }
    let chair = head_name(world, career);
    let items: Vec<MeetingItem> = picks.iter().map(|&id| MeetingItem { player: id, pitch: pitch_for(world, career, id), decision: None }).collect();
    let mut meeting = Meeting { date: career.date, chair: chair.clone(), items, delegated: false, summary: String::new() };
    if career.scouting.delegate {
        meeting.delegated = true;
        let mut names = Vec::new();
        for item in meeting.items.iter_mut().take(meet::DELEGATE_PICKS()) {
            if !career.market.shortlist.contains(&item.player) {
                career.market.shortlist.push(item.player);
            }
            item.decision = Some(Decision::Shortlist);
            if let Some(p) = world.player(item.player) {
                names.push(p.person.full_name());
            }
        }
        meeting.summary = format!("{chair} shortlisted {}.", names.join(", "));
        career.message(
            &chair,
            "Recruitment: this week's top finds",
            format!("I've added this week's best finds to the shortlist: {}. The full reports are on the Scouting screen.", names.join(", ")),
        );
    } else {
        let n = meeting.items.len();
        career.message(
            &chair,
            "Recruitment meeting",
            format!("The recruitment meeting is ready: {n} players to look at this week. Open Scouting, then Meeting, to decide on each."),
        );
    }
    career.scouting.meeting = Some(meeting);
}

/// The player decides on a player at the meeting.
pub fn decide(world: &mut World, career: &mut Career, player: Id, decision: Decision) -> Result<String, String> {
    super::can_act(career)?;
    let name = world.player(player).map(|p| p.person.full_name()).ok_or("unknown player")?;
    let text = match decision {
        Decision::Shortlist => {
            if !career.market.shortlist.contains(&player) {
                career.market.shortlist.push(player);
            }
            format!("{name} is on the shortlist.")
        }
        Decision::Ignore => {
            if !career.scouting.ignored.contains(&player) {
                career.scouting.ignored.push(player);
            }
            career.market.shortlist.retain(|&x| x != player);
            format!("{name} won't come up again.")
        }
        Decision::MoreChecks => second_look(world, career, player)?,
        Decision::Trial => start_trial(world, career, player)?,
    };
    if let Some(m) = career.scouting.meeting.as_mut() {
        if let Some(i) = m.items.iter_mut().find(|i| i.player == player) {
            i.decision = Some(decision);
        }
    }
    Ok(text)
}

pub fn unignore(career: &mut Career, player: Id) {
    if super::can_act(career).is_err() {
        return;
    }
    career.scouting.ignored.retain(|&x| x != player);
}

/// Maximum concurrent targeted player checks each available scout can juggle.
const MAX_TARGETED_PER_SCOUT: usize = 3;
/// Days before the same scout will take a fresh second look at the same player.
const SECOND_LOOK_COOLDOWN_DAYS: i64 = 30;
/// Days before the same scout will re-check a player via single-player scouting.
const SCOUT_RECHECK_COOLDOWN_DAYS: i64 = 7;

/// Schedules a timed, incremental targeted check on one player, enforcing scout
/// availability, per-scout concurrency, per-(player, scout) cooldown, and
/// abroad budget/travel rules.
pub(crate) fn dispatch_targeted(world: &World, career: &mut Career, player: Id, require_fresh_scout: bool) -> Result<(crate::date::Date, String, i64), String> {
    super::can_act(career)?;
    network::ensure(world, career);
    let club = career.club_id;
    let today = career.date;
    let p = world.player(player).ok_or("unknown player")?;
    if p.club_id == Some(club) || p.loan.as_ref().is_some_and(|l| l.parent_id == club) {
        return Err("He already plays for you.".into());
    }
    if career.market.scouting.iter().any(|r| r.player_id == player && r.ready > today) {
        return Err("A scout is already watching him. Wait for the report to come in.".into());
    }
    let available: Vec<&crate::model::Staff> = world
        .club_staff(club)
        .filter(|s| people::is_scout(s) && !career.scouting.stuck.contains_key(&s.id))
        .collect();
    if available.is_empty() {
        return Err("The club has no scouts available to watch him.".into());
    }
    let pending = career.market.scouting.iter().filter(|r| r.ready > today).count();
    let cap = available.len() * MAX_TARGETED_PER_SCOUT;
    if pending >= cap {
        return Err(format!("Your scouts already have {pending} player checks on the go (limit {cap}). Wait for one to finish."));
    }
    let cooldown = if require_fresh_scout { SECOND_LOOK_COOLDOWN_DAYS } else { SCOUT_RECHECK_COOLDOWN_DAYS };
    let recently_seen = |sid: Id| -> bool {
        career
            .scouting
            .opinions
            .iter()
            .any(|o| o.player == player && o.scout == Some(sid) && o.date.days_until(today) < cooldown)
    };
    let ever_seen = |sid: Id| -> bool { career.scouting.opinions.iter().any(|o| o.player == player && o.scout == Some(sid)) };
    let scout_load = |sid: Id| -> usize {
        career
            .market
            .scouting
            .iter()
            .filter(|r| r.ready > today && r.scout_id == Some(sid))
            .count()
    };
    let nation = nation_of(world, p);
    let home = super::home_nation(world, career);
    let abroad = !nation.is_empty() && nation != home;
    let pick = available
        .iter()
        .copied()
        .filter(|s| scout_load(s.id) < MAX_TARGETED_PER_SCOUT)
        .filter(|s| !recently_seen(s.id))
        .max_by_key(|s| {
            (
                !ever_seen(s.id),
                std::cmp::Reverse(scout_load(s.id)),
                people::familiarity(world, career, s, &nation) as i32 + i32::from(s.attributes.judging_ability),
                s.id,
            )
        });
    let Some(scout) = pick else {
        return Err(if require_fresh_scout {
            "Every available scout has already looked at him recently. Wait a month or book a live match watch.".into()
        } else {
            "Your scouts have already looked at him recently or are at full load.".into()
        });
    };
    let mut cost = 0;
    if abroad {
        if !network::abroad_allowed(career) {
            return Err("The scouting budget for trips abroad has run out.".into());
        }
        cost = money::TRIP()[tier(world, career)];
        network::afford(career, cost, "Scouting abroad")?;
        network::spend_deferred(career, "Targeted scouting", cost);
    }
    let fam = people::familiarity(world, career, scout, &nation);
    let days = if abroad {
        (9 - i64::from(scout.personality.adaptability >= 65) - i64::from(fam >= 50.0)).clamp(5, 9)
    } else {
        (6 - i64::from(scout.attributes.judging_ability >= 65) - i64::from(fam >= 60.0)).clamp(3, 6)
    };
    let ready = today.add_days(days);
    let sid = scout.id;
    let sname = scout.person.full_name();
    career.market.scouting.retain(|r| r.player_id != player);
    career.market.scouting.push(super::market::ScoutReport {
        player_id: player,
        ready,
        scout_id: Some(sid),
    });
    Ok((ready, sname, cost))
}

/// Another scout (one who has not seen him recently) is dispatched for a
/// second look; the report arrives after a few days.
pub fn second_look(world: &World, career: &mut Career, player: Id) -> Result<String, String> {
    let (ready, sname, cost) = dispatch_targeted(world, career, player, true)?;
    let cost_note = if cost > 0 { format!(" Travel cost {}.", super::market::money(cost)) } else { String::new() };
    Ok(format!("{sname} is taking a second look — report due {}.{}", crate::talk::day_text(ready), cost_note))
}

pub fn stars_text(half: u8) -> String {
    let s = f32::from(half) / 2.0;
    if half % 2 == 0 {
        format!("{} stars", s as u8)
    } else {
        format!("{s:.1} stars")
    }
}

/// With the head of recruitment in charge, idle scouts get work.
fn delegate_assignments(world: &World, career: &mut Career) {
    let busy: Vec<Id> = career.recruit.assignments.iter().map(|a| a.scout_id).collect();
    let idle: Vec<Id> = world.club_staff(career.club_id).filter(|s| s.role == crate::model::StaffRole::Scout && !busy.contains(&s.id)).map(|s| s.id).collect();
    let need = super::market::squad_need(world, career.club_id);
    let comp = world.club(career.club_id).map(|c| c.competition_id);
    let budget = world.club(career.club_id).map(|c| c.finances.transfer_budget).unwrap_or(0);
    let youth = career.scouting.philosophy == Philosophy::Youth;
    for (i, scout) in idle.into_iter().enumerate() {
        let focus = match (i, comp) {
            (0, Some(id)) if !youth => recruit::Focus::Competition { id },
            (0, _) | (2, _) => recruit::Focus::Youth,
            (1, _) => recruit::Focus::FreeAgents,
            _ => recruit::Focus::Everywhere,
        };
        let brief = recruit::Brief {
            position: need,
            min_age: None,
            max_age: youth.then_some(21),
            max_value: (budget > 0).then_some(budget),
            max_wage: None,
            target: if youth { recruit::Target::Prospect } else { recruit::Target::Squad },
        };
        let _ = recruit::assign_days(world, career, scout, focus, brief, Some(90));
    }
}

// ----------------------------------------------------- watching in person

/// Books someone to watch a player's next match.
pub fn watch(world: &mut World, career: &mut Career, player: Id, watcher: Watcher) -> Result<String, String> {
    super::can_act(career)?;
    let p = world.player(player).ok_or("unknown player")?.clone();
    let club = p.club_id.ok_or("He has no club, so there is no match to watch. Invite him on trial instead.")?;
    if club == career.club_id {
        return Err("He already plays for you.".into());
    }
    if career.scouting.watches.iter().any(|w| w.player == player && !w.done) {
        return Err("Someone is already booked to watch him.".into());
    }
    let today = career.date;
    let f = career
        .season
        .fixtures
        .iter()
        .filter(|f| (f.home == club || f.away == club) && f.result.is_none() && f.date > today && today.days_until(f.date) <= deep::WATCH_AHEAD())
        .filter(|f| f.home != career.club_id && f.away != career.club_id)
        .min_by_key(|f| f.date)
        .cloned()
        .ok_or("He has no match in the next three weeks that you could get to.")?;
    let cost = money::TRIP()[tier(world, career)] * if matches!(watcher, Watcher::Together { .. }) { 2 } else { 1 };
    network::afford(career, cost, "The trip")?;
    let venue = world.club(f.home).map(|c| c.name.clone()).unwrap_or_default();
    let opp = if f.home == club { f.away } else { f.home };
    let opp_name = world.club(opp).map(|c| c.name.clone()).unwrap_or_default();
    let mut who_text = "You".to_string();
    match watcher {
        Watcher::Scout { id } | Watcher::Together { id } => {
            let s = world.staff.iter().find(|s| s.id == id && s.club_id == Some(career.club_id) && people::is_scout(s)).ok_or("Pick one of your scouts.")?;
            who_text = if matches!(watcher, Watcher::Together { .. }) { format!("You and {}", s.person.full_name()) } else { s.person.full_name() };
        }
        Watcher::Me => {}
    }
    if matches!(watcher, Watcher::Me | Watcher::Together { .. }) && super::super::agenda::active(career) {
        // In the diary: a trip to the ground on match day.
        let b = super::super::agenda::Booking {
            kind: super::super::agenda::Kind::Trip,
            date: f.date,
            slot: super::super::agenda::Slot::at(f.ko().saturating_sub(60)),
            invitees: None,
            urgent: true,
            auto: false,
            club: Some(f.home),
            minute: None,
            now: false,
        };
        let _ = super::super::agenda::book(world, career, b);
    }
    network::spend(world, career, "Trips in person", cost);
    career.scouting.watches.push(Watch { player, fixture: f.id, date: f.date, watcher, done: false, outcome: String::new() });
    Ok(format!(
        "{who_text} will watch {} at {venue} against {opp_name} on {}. Trip cost {}.",
        p.person.full_name(),
        crate::talk::day_text(f.date),
        super::market::money(cost)
    ))
}

/// A match was played: watchers at the ground report, and scouts sent to
/// the match file reports on everyone who played.
pub fn after_fixture(world: &World, career: &mut Career, fixture: &super::super::Fixture, outcome: &crate::matchsim::MatchOutcome) {
    let due: Vec<Watch> = career.scouting.watches.iter().filter(|w| !w.done && w.fixture == fixture.id).cloned().collect();
    let match_jobs: Vec<(u32, Id)> =
        career.recruit.assignments.iter().filter(|a| a.focus == recruit::Focus::Match { fixture: fixture.id }).map(|a| (a.id, a.scout_id)).collect();
    if due.is_empty() && match_jobs.is_empty() {
        return;
    }
    let played: Vec<Id> = outcome.players.iter().filter(|l| l.minutes > 0).map(|l| l.id).collect();
    for w in due {
        let Some(p) = world.player(w.player).cloned() else { continue };
        let eff_watcher = match w.watcher {
            Watcher::Scout { id } if !world.staff.iter().any(|s| s.id == id && s.club_id == Some(career.club_id)) => {
                if let Some(x) = career.scouting.watches.iter_mut().find(|x| x.player == w.player && x.fixture == w.fixture && !x.done) {
                    x.done = true;
                    x.outcome = "The scout left the club before the match.".into();
                }
                continue;
            }
            Watcher::Together { id } if !world.staff.iter().any(|s| s.id == id && s.club_id == Some(career.club_id)) => Watcher::Me,
            other => other,
        };
        let line = outcome.players.iter().find(|l| l.id == w.player);
        let text = if !played.contains(&w.player) {
            "He did not play, so there was nothing to see.".to_string()
        } else {
            let (gain, scout) = match eff_watcher {
                Watcher::Me => (deep::WATCH_ME(), None),
                Watcher::Scout { id } => (deep::WATCH_SCOUT(), Some(id)),
                Watcher::Together { id } => (deep::WATCH_SCOUT() + deep::WATCH_TOGETHER(), Some(id)),
            };
            recruit::learn(career, p.id, gain);
            *career.scouting.seen_live.entry(p.id).or_insert(0) += 1;
            let o = match scout {
                Some(s) => opinion::form(world, career, Some(s), &p, true, &[Tag::InPerson]),
                None => opinion::form(world, career, None, &p, true, &[Tag::InPerson]),
            };
            let by = world.staff.iter().find(|s| Some(s.id) == scout).map(|s| (s.id, s.person.full_name()));
            recruit::put_report(career, p.id, by, None);
            if matches!(eff_watcher, Watcher::Together { .. }) {
                // Talking it through at the ground: his form and mood show.
                crate::career::pds::reveal(career, p.id, "seen in person with your scout", false);
            }
            let rating = line.map(|l| format!(" He got a {:.1} rating.", l.rating)).unwrap_or_default();
            format!("Watched {} live.{rating} {}", p.person.full_name(), o.note)
        };
        if let Some(x) = career.scouting.watches.iter_mut().find(|x| x.player == w.player && x.fixture == w.fixture && !x.done) {
            x.done = true;
            x.outcome = text.clone();
        }
        let from = match eff_watcher {
            Watcher::Me => "Scouting diary".to_string(),
            Watcher::Scout { id } | Watcher::Together { id } => world.staff.iter().find(|s| s.id == id).map(|s| s.person.full_name()).unwrap_or_default(),
        };
        let extra =
            if matches!(eff_watcher, Watcher::Together { .. }) { " Talk to your scout from his profile or Contacts to go over what you both saw." } else { "" };
        career.message(&from, &format!("Report from the ground: {}", p.person.full_name()), format!("{text}{extra}"));
    }
    for (aid, scout) in match_jobs {
        let mut names = Vec::new();
        for id in played.iter().copied() {
            let Some(p) = world.player(id).cloned() else { continue };
            if p.club_id == Some(career.club_id) {
                continue;
            }
            recruit::learn(career, id, deep::WATCH_SCOUT());
            *career.scouting.seen_live.entry(id).or_insert(0) += 1;
            let o = opinion::form(world, career, Some(scout), &p, true, &[Tag::InPerson]);
            let name = world.staff.iter().find(|s| s.id == scout).map(|s| (s.id, s.person.full_name()));
            recruit::put_report(career, id, name, Some(aid));
            if o.rec <= Rec::Consider {
                names.push(p.person.full_name());
            }
        }
        if let Some(a) = career.recruit.assignments.iter_mut().find(|a| a.id == aid) {
            a.watched += played.len() as u32;
            a.until = Some(career.date.add_days(-1));
        }
        let who = world.staff.iter().find(|s| s.id == scout).map(|s| s.person.full_name()).unwrap_or_default();
        let best = if names.is_empty() { "Nobody stood out.".to_string() } else { format!("Worth a closer look: {}.", names.join(", ")) };
        career.message(&who, "Match report", format!("I watched the match and filed reports on everyone who played. {best}"));
    }
}

// ------------------------------------------------------------------ trials

/// Whether a player can come on trial: free agents, or fringe players at
/// smaller clubs.
fn trial_ok(world: &World, career: &Career, p: &Player) -> Result<(), String> {
    let Some(c) = p.club_id else { return Ok(()) };
    if c == career.club_id {
        return Err("He already plays for you.".into());
    }
    let theirs = world.club(c).ok_or("unknown club")?;
    let mine = world.club(career.club_id).ok_or("no club")?;
    let fringe = super::market::role_at(world, c, p) >= super::market::Role::Backup || p.squad == crate::model::SquadRole::Youth;
    if theirs.reputation > mine.reputation || !fringe {
        return Err(format!("{} won't let him go on trial: he is part of their plans.", theirs.name));
    }
    Ok(())
}

pub fn start_trial(world: &mut World, career: &mut Career, player: Id) -> Result<String, String> {
    super::can_act(career)?;
    let p = world.player(player).ok_or("unknown player")?.clone();
    trial_ok(world, career, &p)?;
    if career.scouting.trials.iter().any(|t| !t.done && t.player == player) {
        return Err("He is already on trial.".into());
    }
    if career.scouting.trials.iter().filter(|t| !t.done).count() >= 3 {
        return Err("Three players are already on trial. Wait for one to finish.".into());
    }
    let cost = money::TRIAL()[tier(world, career)];
    network::afford(career, cost, "A trial")?;
    network::spend(world, career, "Trials", cost);
    let end = career.date.add_days(deep::TRIAL_DAYS());
    career.scouting.trials.push(Trial { player, start: career.date, end, done: false, verdict: String::new() });
    Ok(format!(
        "{} trains with us until {}. The coaches will report at the end of the week (cost {}).",
        p.person.full_name(),
        crate::talk::day_text(end),
        super::market::money(cost)
    ))
}

fn trials(world: &World, career: &mut Career) {
    let today = career.date;
    let due: Vec<Id> = career.scouting.trials.iter().filter(|t| !t.done && t.end <= today).map(|t| t.player).collect();
    for id in due {
        let Some(p) = world.player(id).cloned() else { continue };
        recruit::learn(career, id, 100);
        *career.scouting.seen_live.entry(id).or_insert(0) += 2;
        let o = opinion::form(
            world,
            career,
            head(world, career).map(|(i, _)| i).filter(|i| world.staff.iter().any(|s| s.id == *i && people::is_scout(s))),
            &p,
            true,
            &[Tag::Trial],
        );
        let lvl = level(world, career);
        let pro = p.hidden.personality.professionalism;
        let attitude = if pro >= 70 {
            "First out on the training pitch every day and last off it."
        } else if pro <= 35 {
            "Talented, but he coasted through some sessions."
        } else {
            "Worked hard and fitted in well."
        };
        let level_text = if f64::from(p.ability) >= lvl + 2.0 {
            "He looked comfortably at our level."
        } else if f64::from(p.ability) >= lvl - 4.0 {
            "He held his own with the first team."
        } else {
            "He was off the pace of the first team."
        };
        let verdict = format!("{level_text} {attitude} Recommendation: {}.", o.rec.label().to_lowercase());
        if let Some(t) = career.scouting.trials.iter_mut().find(|t| t.player == id && !t.done) {
            t.done = true;
            t.verdict = verdict.clone();
        }
        let coach = world
            .club_staff(career.club_id)
            .find(|s| s.role == crate::model::StaffRole::AssistantManager)
            .map(|s| s.person.full_name())
            .unwrap_or_else(|| "First-team coach".into());
        career.message(
            &coach,
            &format!("Trial over: {}", p.person.full_name()),
            format!("{verdict} We now know everything about him: his full profile and report are open."),
        );
    }
}

// ------------------------------------------------------------- references

pub fn ask_references(world: &mut World, career: &mut Career, player: Id) -> Result<String, String> {
    super::can_act(career)?;
    let p = world.player(player).ok_or("unknown player")?;
    if p.club_id == Some(career.club_id) {
        return Err("He already plays for you.".into());
    }
    let name = p.person.full_name();
    let c = career.scouting.checks.entry(player).or_default();
    if c.references.is_some() {
        return Err("References are already in hand or on the way.".into());
    }
    let cost = money::REFERENCES()[tier(world, career)];
    network::afford(career, cost, "Asking around")?;
    network::spend(world, career, "References and medicals", cost);
    let ready = career.date.add_days(deep::REFERENCE_DAYS());
    career.scouting.checks.entry(player).or_default().references = Some(ready);
    Ok(format!("The scouts will speak to {name}'s former coaches and teammates. References due {}.", crate::talk::day_text(ready)))
}

fn references(world: &World, career: &mut Career) {
    let today = career.date;
    let due: Vec<Id> = career
        .scouting
        .checks
        .iter()
        .filter(|(_, c)| !c.references_done && c.references.is_some_and(|d| d <= today))
        .map(|(id, _)| *id)
        .collect();
    for id in due {
        if let Some(c) = career.scouting.checks.get_mut(&id) {
            c.references_done = true;
        }
        let Some(p) = world.player(id) else { continue };
        recruit::learn(career, id, 10);
        crate::career::pds::reveal(career, id, "former coaches and teammates", true);
        career.message(
            &head_name(world, career),
            &format!("References: {}", p.person.full_name()),
            "The references are in. You will find what his former coaches and teammates said under Character in his scouting report.".into(),
        );
    }
}

pub fn medical(world: &mut World, career: &mut Career, player: Id) -> Result<String, String> {
    super::can_act(career)?;
    let p = world.player(player).ok_or("unknown player")?;
    if p.club_id == Some(career.club_id) {
        return Err("He already plays for you.".into());
    }
    let name = p.person.full_name();
    let medics = world.club_staff(career.club_id).any(|s| matches!(s.role.base(), crate::model::StaffRole::Physio) || s.attributes.medical >= 50);
    if !medics {
        return Err("The club has no medical staff to run a check.".into());
    }
    if career.scouting.checks.get(&player).is_some_and(|c| c.medical.is_some()) {
        return Err("The medical team already checked him.".into());
    }
    let cost = money::MEDICAL()[tier(world, career)];
    network::afford(career, cost, "A medical check")?;
    network::spend(world, career, "References and medicals", cost);
    career.scouting.checks.entry(player).or_default().medical = Some(career.date);
    Ok(format!("The medical team went through {name}'s records. The result is under Medical in his report."))
}

// ------------------------------------------------------------ monthly

fn monthly(world: &mut World, career: &mut Career) {
    // Price samples for the players the club follows.
    let today = career.date;
    let follow: Vec<Id> =
        career.market.shortlist.iter().copied().chain(career.scouting.opinions.iter().filter(|o| o.date.days_until(today) <= 90).map(|o| o.player)).collect();
    for id in follow {
        if let Some(p) = world.player(id) {
            let v = (p.value as f64 * career.market.inflation) as i64;
            let list = career.scouting.prices.entry(id).or_default();
            if list.last().is_none_or(|(d, _)| *d != today) {
                list.push((today, v));
            }
            if list.len() > 12 {
                list.remove(0);
            }
        }
    }
    if career.scouting.prices.len() > 400 {
        let keep = career.market.shortlist.clone();
        let mut excess = career.scouting.prices.len() - 400;
        career.scouting.prices.retain(|id, _| {
            if excess > 0 && !keep.contains(id) {
                excess -= 1;
                false
            } else {
                true
            }
        });
    }
    // Partnerships renew each season (paused if the scouting budget cannot cover them).
    let year = career.season.year;
    let due: Vec<Id> = career.scouting.partners.iter().filter(|p| p.paid != year).map(|p| p.club).collect();
    for club_id in due {
        let price = network::partner_price(world, career);
        if network::afford(career, price, "Partner clubs").is_ok() {
            network::spend(world, career, "Partner clubs", price);
            if let Some(p) = career.scouting.partners.iter_mut().find(|p| p.club == club_id) {
                p.paid = year;
            }
        } else {
            let cname = world.club(club_id).map(|c| c.name.clone()).unwrap_or_default();
            career.message(
                &head_name(world, career),
                "Partner club paused",
                format!("The scouting budget cannot cover the {} annual fee for {cname}, so the partnership is paused.", super::market::money(price)),
            );
        }
    }
    partner_picks(world, career);
    schools(world, career);
}

fn partner_picks(world: &World, career: &mut Career) {
    let year = career.season.year;
    let partners: Vec<Id> = career.scouting.partners.iter().filter(|p| p.paid == year).map(|p| p.club).collect();
    for club_id in partners {
        let mut kids: Vec<&Player> = world.squad(club_id).filter(|p| world.age(&p.person) <= 21).collect();
        kids.sort_by_key(|p| (std::cmp::Reverse(p.hidden.potential), p.id));
        let picks: Vec<Player> = kids.into_iter().filter(|p| !career.scouting.ignored.contains(&p.id)).take(club::PARTNER_PICKS()).cloned().collect();
        if picks.is_empty() {
            continue;
        }
        let mut names = Vec::new();
        for p in &picks {
            recruit::learn(career, p.id, 30);
            opinion::form(world, career, None, p, false, &[Tag::Partner]);
            recruit::put_report(career, p.id, None, None);
            names.push(p.person.full_name());
        }
        let club_name = world.club(club_id).map(|c| c.name.clone()).unwrap_or_default();
        career.message(
            &club_name,
            "First pick from our partners",
            format!("{club_name} put forward their best youngsters for you to look at first: {}.", names.join(", ")),
        );
    }
}

fn schools(world: &mut World, career: &mut Career) {
    let level = career.scouting.schools.level;
    if level == 0 {
        return;
    }
    let cost = network::school_price(world, career, level);
    if network::afford(career, cost, "Schools network").is_err() {
        career.message(
            &head_name(world, career),
            "Schools network paused",
            format!("The scouting budget has run out ({} needed), so the schools network is paused this month.", super::market::money(cost)),
        );
        return;
    }
    network::spend(world, career, "Schools network", cost);
    let year = career.season.year;
    if career.scouting.schools.paid_year != year {
        career.scouting.schools.paid_year = year;
        career.scouting.schools.season_points = 0;
    }
    career.scouting.schools.season_points = career.scouting.schools.season_points.saturating_add(u16::from(level));
    let today = career.date;
    let mut rng = Rng::new(career.seed ^ hash_str(&format!("schools-{today}")));
    if !rng.chance(0.2 * f64::from(level)) {
        return;
    }
    let home = super::home_nation(world, career);
    let locals: Vec<&Player> = world.players.iter().filter(|p| p.person.nationality == home).collect();
    if locals.len() < 2 {
        return;
    }
    let first = rng.pick(&locals).person.first_name.clone();
    let last = rng.pick(&locals).person.last_name.clone();
    let age = rng.range_u32(12, 15) as u8;
    let position = *rng.pick(&Position::ALL);
    let promise = (1 + rng.range_u32(0, 2) + u32::from(level).min(2) * u32::from(rng.chance(0.5))).min(5) as u8;
    let intake = super::super::academy::intake_year(career);
    let ready_for = intake + i32::from(15u8.saturating_sub(age));
    let find = SchoolFind { name: format!("{first} {last}"), age, position, promise, found: today, ready_for, joined: None };
    let line = format!(
        "Our schools scouts found {}, a {}-year-old {} with {} promise. He can join the academy at the {} intake.",
        find.name,
        age,
        crate::talk::position_word(position),
        ["little", "some", "real", "a lot of", "outstanding"][usize::from(promise.clamp(1, 5) - 1)],
        ready_for
    );
    career.scouting.schools.finds.push(find);
    if career.scouting.schools.finds.len() > 40 {
        career.scouting.schools.finds.remove(0);
    }
    career.message("Schools network", "A local find", line);
}

/// Positions of schools finds due at `year`'s intake, so `academy` rolls their
/// attributes and ability for the right position from the start.
pub(crate) fn due_school_positions(career: &Career, year: i32) -> Vec<Position> {
    career
        .scouting
        .schools
        .finds
        .iter()
        .filter(|f| f.joined.is_none() && f.ready_for <= year)
        .map(|f| f.position)
        .collect()
}

/// At intake: schools finds who are due take the places of new domestic
/// youngsters (keeping the find's name and promise lift, with position already
/// rolled cleanly before attributes were generated).
pub(crate) fn intake_names(world: &mut World, career: &mut Career, year: i32, domestic_ids: &[Id], club_rep: u8) {
    let due: Vec<usize> = career.scouting.schools.finds.iter().enumerate().filter(|(_, f)| f.joined.is_none() && f.ready_for <= year).map(|(i, _)| i).collect();
    for (slot, i) in due.into_iter().zip(domestic_ids.iter()) {
        let f = career.scouting.schools.finds[slot].clone();
        if let Some(p) = world.players.iter_mut().find(|p| p.id == *i) {
            let mut parts = f.name.splitn(2, ' ');
            p.person.first_name = parts.next().unwrap_or_default().to_string();
            p.person.last_name = parts.next().unwrap_or_default().to_string();
            let raw_pot = f64::from(p.hidden.potential) + f64::from(f.promise);
            p.hidden.potential = crate::worldgen::players::compress_potential(p.ability, raw_pot);
            let age = p.person.birth_date.age_on(career.date);
            p.value = crate::worldgen::market_value_with_rep(p, age, Some(club_rep));
        }
        career.scouting.schools.finds[slot].joined = Some(*i);
    }
}
