//! Looking after the players: individual training, mentoring, returns from
//! injury, welfare (homesickness, family worries, nights out, settling in),
//! discipline, the captain as go-between and team bonding.

use crate::career::{dynamics, extra, market, pds, training, Career};
use crate::model::{Attributes, Id, Position, SquadRole, World};
use crate::pds::Kind;

use super::{competence, delegated, holder, holder_name, log, profile, Action, Duty, Holder, Job};

crate::knobs! {
    KNOBS in "duties.care", group "club", section "Delegation: players and dressing room";
    /// Chance a welfare problem is eased each week, for the best person (scaled down for weaker ones).
    pub WELFARE_CHANCE: f64 = 0.7;
    /// Days at the club after which a new signing can be helped to settle.
    pub SETTLE_AFTER: i64 = 21;
    /// Mood lift when the captain settles a grievance.
    pub GRIEVANCE_LIFT: i32 = 6;
    /// Mood lift for everyone from a team-bonding event.
    pub BONDING_LIFT: i32 = 3;
    /// Days between team-bonding events.
    pub BONDING_GAP: i64 = 45;
    /// Days a player rushed back is fragile.
    pub EASE_DAYS: i64 = 7;
    /// Injuries this long (days) or longer are eased back by a cautious physio.
    pub EASE_FROM: u16 = 14;
}

fn name(world: &World, id: Id) -> String {
    world.player(id).map(|p| p.person.full_name()).unwrap_or_default()
}

fn seniors(world: &World, career: &Career) -> Vec<Id> {
    world.squad(career.club_id).filter(|p| p.squad == SquadRole::Senior && p.loan.is_none()).map(|p| p.id).collect()
}

pub(crate) fn daily(world: &mut World, career: &mut Career) {
    if !career.seat.manager {
        return;
    }
    let today = career.date;
    if today.day == 1 {
        if delegated(career, Duty::IndividualTraining) {
            individual(world, career);
        }
        if delegated(career, Duty::Mentoring) {
            mentoring(world, career);
        }
    }
    if delegated(career, Duty::ReturnFromInjury) {
        returns(world, career);
    }
    if today.weekday() == 2 && delegated(career, Duty::Welfare) {
        welfare(world, career);
    }
    if delegated(career, Duty::Discipline) {
        discipline(world, career);
    }
    if today.weekday() == 0 && delegated(career, Duty::Captain) {
        captain(world, career);
    }
    if today.weekday() == 4 && delegated(career, Duty::TeamBonding) {
        bonding_check(world, career);
    }
}

// ------------------------------------------------------- individual work

/// The weakest key attribute for a player's position.
fn weakest(p: &crate::model::Player) -> Option<String> {
    Attributes::NAMES
        .iter()
        .take(Attributes::CORE)
        .filter(|n| crate::worldgen::players::emphasis(p.position, n) == 1)
        .min_by_key(|n| p.attributes.get(n).unwrap_or(0))
        .map(|n| n.to_string())
}

fn individual(world: &mut World, career: &mut Career) {
    training::ensure(world, career);
    let ids = seniors(world, career);
    let mut picks = Vec::new();
    for id in ids {
        let Some(p) = world.player(id) else { continue };
        if career.training.players.get(&id).is_some_and(|t| t.focus.is_some()) {
            continue;
        }
        if let Some(a) = weakest(p) {
            picks.push((id, a));
        }
    }
    if picks.is_empty() {
        return;
    }
    // One message for the month rather than one per player.
    let h = holder(career, Duty::IndividualTraining);
    let who = holder_name(world, career, h);
    let list: Vec<String> = picks.iter().take(12).map(|(id, a)| format!("{} ({})", name(world, *id), a.replace('_', " "))).collect();
    for (id, a) in picks.into_iter().take(12) {
        let job = Job::new(
            Duty::IndividualTraining,
            format!("Extra work on {} for {}", a.replace('_', " "), name(world, id)),
            format!("{} is weakest at {} for a player in his position.", name(world, id), a.replace('_', " ")),
            Action::Focus { player_id: id, attribute: a },
        );
        if matches!(super::mode(career, Duty::IndividualTraining), super::Mode::Tell | super::Mode::Quiet) {
            // Settings change quietly; one summary follows.
            let _ = run_quiet(world, career, &job);
        } else {
            super::act_job(world, career, job);
        }
    }
    if super::mode(career, Duty::IndividualTraining) == super::Mode::Tell {
        career.message(&who, "Individual training", format!("New individual work this month: {}.", list.join(", ")));
    }
}

fn run_quiet(world: &mut World, career: &mut Career, job: &Job) -> Result<String, String> {
    let who = holder_name(world, career, holder(career, job.duty));
    let r = super::run(world, career, &job.action);
    if let Ok(t) = &r {
        log(career, job.duty, &who, format!("{}. {t}", job.title));
    }
    r
}

pub(crate) fn set_focus(world: &World, career: &mut Career, player: Id, attribute: &str) -> Result<String, String> {
    training::apply(world, career, training::Change::Focus { player, attribute: Some(attribute.to_string()) })?;
    Ok(format!("{} works on {} in training.", name(world, player), attribute.replace('_', " ")))
}

fn mentoring(world: &mut World, career: &mut Career) {
    training::ensure(world, career);
    let today = career.date;
    let max = profile::opt(career, Duty::Mentoring, "pairs") as usize;
    let have = career.training.players.values().filter(|t| t.mentor.is_some()).count();
    if have >= max {
        return;
    }
    let ids = seniors(world, career);
    let age = |id: Id| world.player(id).map(|p| p.person.birth_date.age_on(today)).unwrap_or(30);
    let mut young: Vec<Id> = ids.iter().copied().filter(|id| age(*id) <= 21 && career.training.players.get(id).is_none_or(|t| t.mentor.is_none())).collect();
    young.sort_by_key(|id| std::cmp::Reverse(world.player(*id).map(|p| p.hidden.potential).unwrap_or(0)));
    let mut busy: std::collections::BTreeMap<Id, usize> = std::collections::BTreeMap::new();
    for t in career.training.players.values() {
        if let Some(m) = t.mentor {
            *busy.entry(m).or_insert(0) += 1;
        }
    }
    let mut jobs = Vec::new();
    for y in young.into_iter().take(max - have) {
        let Some(yp) = world.player(y) else { continue };
        let group = |pos: Position| match pos {
            Position::GK => 0,
            Position::CB | Position::LB | Position::RB => 1,
            Position::DM | Position::CM | Position::AM => 2,
            _ => 3,
        };
        // A professional, settled senior pro, ideally in the same part of the pitch.
        let pick = ids
            .iter()
            .copied()
            .filter(|m| *m != y && age(*m) >= 27 && busy.get(m).copied().unwrap_or(0) < 2)
            .filter_map(|m| world.player(m).map(|p| (m, p)))
            .filter(|(_, p)| p.hidden.personality.professionalism >= 60)
            .max_by_key(|(m, p)| {
                let c = &p.hidden.personality;
                let same = if group(p.position) == group(yp.position) { 25 } else { 0 };
                (u32::from(c.professionalism) + u32::from(c.ambition) / 2 + u32::from(p.attributes.leadership) / 2 + same, *m)
            })
            .map(|(m, _)| m);
        let Some(m) = pick else { continue };
        *busy.entry(m).or_insert(0) += 1;
        let job = Job::new(
            Duty::Mentoring,
            format!("{} to mentor {}", name(world, m), name(world, y)),
            format!("{} is a model professional and plays in a similar part of the pitch; {} would pick up his habits.", name(world, m), name(world, y)),
            Action::Mentor { player_id: y, mentor_id: m },
        );
        jobs.push(job);
    }
    for job in jobs {
        super::act_job(world, career, job);
    }
}

pub(crate) fn set_mentor(world: &World, career: &mut Career, player: Id, mentor: Id) -> Result<String, String> {
    training::apply(world, career, training::Change::Mentor { player, mentor: Some(mentor) })?;
    Ok(format!("{} now mentors {}.", name(world, mentor), name(world, player)))
}

// --------------------------------------------------------------- injuries

fn returns(world: &mut World, career: &mut Career) {
    let risk = profile::risk(career, Duty::ReturnFromInjury);
    let club = career.club_id;
    let next = career.next_fixture().cloned();
    let open: Vec<(Id, u16, u16, extra::medical::Treatment)> =
        career.extra.medical.open.iter().filter_map(|(id, i)| career.players.get(id).map(|s| (*id, s.injury_days, i.total_days, i.treatment))).collect();
    for (id, left, total, treatment) in open {
        if world.player(id).is_none_or(|p| p.club_id != Some(club)) {
            continue;
        }
        let key = format!("return-{id}-{total}");
        if career.duties.done.contains(&key) {
            continue;
        }
        match risk {
            profile::Risk::Bold => {
                // Regulars only, for a match in the next few days, in the last stretch.
                let regular = world.player(id).is_some_and(|p| matches!(market::role_at(world, club, p), market::Role::Star | market::Role::Key | market::Role::Regular));
                let soon = next.as_ref().is_some_and(|f| career.date.days_until(f.date) <= 3 && u32::from(left) > 0);
                let late = left <= 10 && u32::from(left) * 10 <= u32::from(total) * 4;
                if regular && soon && late && treatment == extra::medical::Treatment::Physio {
                    career.duties.done.insert(key);
                    let opp = next.as_ref().map(|f| if f.home == club { f.away } else { f.home }).and_then(|o| world.club(o)).map(|c| c.short_name.clone());
                    let job = Job::new(
                        Duty::ReturnFromInjury,
                        format!("Rush {} back for {}", name(world, id), opp.unwrap_or_else(|| "the next match".into())),
                        format!(
                            "{} has {left} days of his {total}-day injury to go. He could play now, but would be fragile for three weeks.",
                            name(world, id)
                        ),
                        Action::Return { player_id: id, rush: true },
                    );
                    super::act_job(world, career, job);
                }
            }
            profile::Risk::Cautious => {
                if left == 1 && total >= EASE_FROM() {
                    career.duties.done.insert(key);
                    let job = Job::new(
                        Duty::ReturnFromInjury,
                        format!("Ease {} back with a week of light training", name(world, id)),
                        format!(
                            "{} is nearly over a {total}-day injury. A week of light work and no starts lowers the chance of it coming back.",
                            name(world, id)
                        ),
                        Action::Return { player_id: id, rush: false },
                    );
                    super::act_job(world, career, job);
                }
            }
            profile::Risk::Balanced => {}
        }
    }
}

pub(crate) fn bring_back(world: &mut World, career: &mut Career, player: Id, rush: bool) -> Result<String, String> {
    if rush {
        return extra::medical::treat(world, career, player, extra::medical::Treatment::Rushed);
    }
    let until = career.date.add_days(EASE_DAYS());
    career.duties.easing.insert(player, until);
    if let Some(t) = career.training.players.get_mut(&player) {
        t.load = training::PlayerLoad::Light;
    }
    Ok(format!("{} trains lightly and is not picked to start until {until}.", name(world, player)))
}

// ---------------------------------------------------------------- welfare

const WELFARE: [Kind; 5] = [Kind::Homesick, Kind::FamilyWorries, Kind::Distracted, Kind::Hungover, Kind::Unsettled];

fn welfare(world: &mut World, career: &mut Career) {
    let h = holder(career, Duty::Welfare);
    let skill = f64::from(competence(world, career, Duty::Welfare, h).unwrap_or(50));
    let ids = seniors(world, career);
    let mut rng = career.rng("welfare");
    for id in &ids {
        for k in WELFARE {
            if !pds::has(career, *id, k) {
                continue;
            }
            if !rng.chance(WELFARE_CHANCE() * (0.4 + skill / 166.0)) {
                continue;
            }
            let what = crate::pds::def(k).name.to_lowercase();
            let job = Job::new(
                Duty::Welfare,
                format!("Help {} with being {what}", name(world, *id)),
                format!("{} has been {what}. A quiet word and some practical help would ease it.", name(world, *id)),
                Action::Settle { player_id: *id, state: k },
            );
            super::act_job(world, career, job);
            break;
        }
    }
    // Family liaison: new signings from far away get help to settle.
    if !profile::on(career, Duty::Welfare, "family") {
        return;
    }
    let today = career.date;
    let nation = world.club(career.club_id).map(|c| c.nation.clone()).unwrap_or_default();
    for id in ids {
        let Some(joined) = career.dynamics.joined.get(&id).copied() else { continue };
        let days = joined.days_until(today);
        if !(SETTLE_AFTER()..=120).contains(&days) || pds::has(career, id, Kind::SettledIn) || career.duties.done.contains(&format!("settle-{id}")) {
            continue;
        }
        let far = world.player(id).is_some_and(|p| p.person.nationality != nation);
        if !far {
            continue;
        }
        career.duties.done.insert(format!("settle-{id}"));
        let job = Job::new(
            Duty::Welfare,
            format!("Help {} and his family settle", name(world, id)),
            format!("{} moved from abroad {days} days ago. A family liaison (house, schools, language lessons) helps him feel at home.", name(world, id)),
            Action::Settle { player_id: id, state: Kind::SettledIn },
        );
        super::act_job(world, career, job);
    }
}

pub(crate) fn settle(world: &World, career: &mut Career, player: Id, kind: Kind) -> Result<String, String> {
    let p = world.player(player).cloned().ok_or("no such player")?;
    let who = holder_name(world, career, holder(career, Duty::Welfare));
    if kind == Kind::SettledIn {
        pds::put(world, career, &p, Kind::SettledIn, 1.0, "the club helped his family settle", Some(who));
        career.talk.shift_mood(player, 3);
        return Ok(format!("{} and his family are settling in well.", p.person.full_name()));
    }
    let what = crate::pds::def(kind).name.to_lowercase();
    if pds::clear(career, player, kind, "the club's welfare work") {
        career.talk.shift_mood(player, 2);
        Ok(format!("{} is no longer {what}.", p.person.full_name()))
    } else {
        Ok(format!("{} is already over it.", p.person.full_name()))
    }
}

// ------------------------------------------------------------- discipline

fn discipline(world: &mut World, career: &mut Career) {
    let strict = profile::opt(career, Duty::Discipline, "strictness");
    let open: Vec<(u32, Id, extra::discipline::Kind)> =
        career.extra.discipline.incidents.iter().filter(|i| i.step.is_none()).map(|i| (i.id, i.player, i.kind)).collect();
    for (id, player, kind) in open {
        if career.duties.done.contains(&format!("discipline-{id}")) {
            continue;
        }
        career.duties.done.insert(format!("discipline-{id}"));
        // Steps: 0 let it go, 1 a warning, 2 a fine, 3 a heavy fine.
        let base: i64 = match kind {
            extra::discipline::Kind::RedCard | extra::discipline::Kind::BustUp => 2,
            _ => 1,
        };
        let step = (base + strict - 1).clamp(0, 3) as u8;
        let what = match step {
            0 => "let it go",
            1 => "a warning",
            2 => "a fine",
            _ => "a heavy fine",
        };
        let harsher = (step + 1).min(3);
        let job = Job::new(
            Duty::Discipline,
            format!("{} for {} ({})", capital(what), name(world, player), kind.label().to_lowercase()),
            format!("{} by your code: {}.", kind.label(), what),
            Action::Discipline { incident: id, step },
        )
        .slip(
            Action::Discipline { incident: id, step: harsher },
            format!("came down too hard on {}, who feels he was made an example of.", name(world, player)),
            0,
        );
        super::act_job(world, career, job);
    }
}

fn capital(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
        None => String::new(),
    }
}

// ---------------------------------------------------------------- captain

fn captain(world: &mut World, career: &mut Career) {
    let Some(cap) = dynamics::captain(world, career) else { return };
    let ids = seniors(world, career);
    let mut moods: Vec<(Id, i8)> = ids.iter().filter(|id| **id != cap).map(|id| (*id, career.talk.mood(*id))).collect();
    moods.sort_by_key(|(id, m)| (*m, *id));
    let avg = if ids.is_empty() { 0 } else { ids.iter().map(|id| i32::from(career.talk.mood(*id))).sum::<i32>() / ids.len() as i32 };
    let unhappy: Vec<&(Id, i8)> = moods.iter().filter(|(_, m)| *m <= -20).take(3).collect();
    let feel = match avg {
        a if a >= 25 => "in good spirits",
        a if a >= 5 => "fine on the whole",
        a if a >= -10 => "a bit flat",
        _ => "unhappy",
    };
    let who = holder_name(world, career, holder(career, Duty::Captain));
    let cap_name = name(world, cap);
    let mut body = format!("I met {cap_name} this week. He says the dressing room is {feel}.");
    if unhappy.is_empty() {
        body.push_str(" Nobody is complaining.");
    } else {
        let list: Vec<String> = unhappy.iter().map(|(id, _)| name(world, *id)).collect();
        body.push_str(&format!(" The ones to watch: {}.", list.join(", ")));
    }
    career.message(&who, &format!("Dressing room: {feel}"), body);
    log(career, Duty::Captain, &who, format!("Weekly word with {cap_name}: the dressing room is {feel}."));
    // The captain has a word with the unhappiest, if he is the kind who can.
    let leader = world.player(cap).map(|p| p.attributes.leadership).unwrap_or(50);
    if let Some((id, _)) = unhappy.first() {
        if leader >= 55 && career.talk.mood(cap) >= 0 {
            let job = Job::new(
                Duty::Captain,
                format!("{cap_name} to have a word with {}", name(world, *id)),
                format!("{} is unhappy. As captain, {cap_name} could calm things before they grow.", name(world, *id)),
                Action::Grievance { player_id: *id },
            );
            super::act_job(world, career, job);
        }
    }
}

pub(crate) fn grievance(world: &World, career: &mut Career, player: Id) -> Result<String, String> {
    let cap = dynamics::captain(world, career).ok_or("there is no captain")?;
    let leader = world.player(cap).map(|p| i32::from(p.attributes.leadership)).unwrap_or(50);
    let lift = GRIEVANCE_LIFT() * leader / 70;
    career.talk.shift_mood(player, lift);
    Ok(format!("{} had a word with {}; he feels better about things.", name(world, cap), name(world, player)))
}

// ------------------------------------------------------------ team bonding

fn bonding_check(world: &mut World, career: &mut Career) {
    let last = career.duties.done.iter().filter_map(|k| k.strip_prefix("bonding-")).filter_map(|d| d.parse::<i64>().ok()).max();
    let today_n = i64::from(career.date.year) * 372 + i64::from(career.date.month) * 31 + i64::from(career.date.day);
    if last.is_some_and(|l| today_n - l < BONDING_GAP()) {
        return;
    }
    let cliques = dynamics::cliques(world, career);
    let cohesion = dynamics::cohesion(world, career, &cliques);
    let line = profile::opt(career, Duty::TeamBonding, "cohesion_below");
    let slump = career.pds.teams.get(&career.club_id).is_some_and(|l| l.iter().any(|s| matches!(s.kind, Kind::LosingSlump | Kind::DividedDressingRoom)));
    if i64::from(cohesion) >= line && !slump {
        return;
    }
    career.duties.done.insert(format!("bonding-{today_n}"));
    let tier = world.club(career.club_id).map(|c| crate::worldgen::tier_index(c.tier)).unwrap_or(2);
    let (idea, cost) = [
        ("a weekend away at a training resort", 90_000),
        ("a team trip to a race meeting", 35_000),
        ("a paintball day and dinner", 12_000),
        ("a team meal at a good restaurant", 5_000),
        ("a bowling night and a curry", 2_000),
    ][tier];
    let job = Job::new(
        Duty::TeamBonding,
        format!("Team bonding: {idea}"),
        format!("Cohesion is {cohesion} (your line is {line}). {} for {} would bring the group together.", capital(idea), market::money(cost)),
        Action::Bonding { cost, idea: idea.into() },
    )
    .cost(cost)
    .slip(
        Action::Bonding { cost, idea: format!("{idea} (it got out of hand)") },
        format!("organised {idea}, and it got out of hand: a few players are worse for wear."),
        cost,
    );
    super::act_job(world, career, job);
}

pub(crate) fn bonding(world: &mut World, career: &mut Career, cost: i64, idea: &str) -> Result<String, String> {
    let club = career.club_id;
    let c = world.clubs.iter_mut().find(|c| c.id == club).ok_or("no club")?;
    if c.finances.balance < cost {
        return Err(format!("the club cannot afford {}", market::money(cost)));
    }
    c.finances.balance -= cost;
    if let Some(cs) = career.clubs.get_mut(&club) {
        cs.ledger.fees_and_bonuses += cost;
    }
    let ids = seniors(world, career);
    for id in &ids {
        career.talk.shift_mood(*id, BONDING_LIFT());
    }
    pds::put_team(career, club, Kind::UnitedDressingRoom, 0.8, "team bonding");
    if idea.contains("out of hand") {
        let mut rng = career.rng("bonding-hangover");
        for id in ids.iter().filter(|_| rng.chance(0.15)).take(3) {
            if let Some(p) = world.player(*id).cloned() {
                pds::put(world, career, &p, Kind::Hungover, 0.8, "the team night out", None);
            }
        }
    }
    Ok(format!("The squad went on {idea}; spirits are up."))
}

#[allow(dead_code)]
fn holder_is_staff(h: Holder) -> bool {
    matches!(h, Holder::Staff { .. })
}
