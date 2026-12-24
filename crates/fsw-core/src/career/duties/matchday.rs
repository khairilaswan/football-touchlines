//! Match-day duties: rotating tired players, picking the goalkeeper, the
//! bench's jobs during matches (substitutions, shouts, team talks), the
//! press conference and the analyst's review with one change.

use serde::{Deserialize, Serialize};

use crate::career::calendar::{Fixture, FixtureKind};
use crate::career::{extra, sheets, Career};
use crate::date::Date;
use crate::model::{Id, Player, Position, SquadRole, World};
use crate::tactics::{SetPieceTakers, SetPieces, Touchline};

use super::{competence, delegated, holder, holder_name, log, profile, Action, Duty, Holder, Job};

crate::knobs! {
    KNOBS in "duties.matchday", group "club", section "Delegation: match day";
    /// Condition shift of the rest line for a cautious and a bold limit.
    pub REST_SHIFT: (f32, f32) = (0.04, -0.06);
    /// A starter whose workload (acute over chronic) is above this is
    /// rotated first in cup ties.
    pub LOAD_RATIO: f32 = 1.3;
    /// Mood lift (or drop) of a team talk given by staff, against your own.
    pub TALK_WEIGHT: f32 = 0.8;
    /// How much the analyst's suggested change moves a team instruction.
    pub TWEAK_STEP: u8 = 10;
    /// Furthest the analyst moves any one instruction from your own plan.
    pub MAX_DRIFT: i16 = 20;
}

/// Changes staff made to the side for one match.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Lineup {
    pub fixture: u32,
    pub date: Date,
    /// Players left out (rested, eased back).
    #[serde(default)]
    pub rest: Vec<Id>,
    /// Players who must start (promises).
    #[serde(default)]
    pub start: Vec<Id>,
    #[serde(default)]
    pub keeper: Option<Id>,
}

/// One change to the team instructions, from the analyst's review.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Tweak {
    /// "mentality", "pressing", "line_height", "tempo", "width" or "directness".
    pub field: String,
    pub delta: i8,
}

impl Tweak {
    fn label(&self) -> String {
        let (up, down) = match self.field.as_str() {
            "mentality" => ("more attacking", "more cautious"),
            "pressing" => ("press higher", "press less"),
            "line_height" => ("a higher defensive line", "a deeper defensive line"),
            "tempo" => ("quicker passing", "more patient passing"),
            "width" => ("wider in possession", "narrower in possession"),
            "directness" => ("more direct", "shorter passing"),
            _ => ("more", "less"),
        };
        if self.delta >= 0 { up } else { down }.to_string()
    }
}

/// The changes for the player's club in a match today, if any.
pub fn lineup_today<'a>(career: &'a Career, club: Id) -> Option<&'a Lineup> {
    if club != career.club_id || !career.seat.manager {
        return None;
    }
    let f = career.season.fixtures.iter().find(|f| f.date == career.date && f.result.is_none() && (f.home == club || f.away == club))?;
    career.duties.lineups.iter().find(|l| l.fixture == f.id)
}

fn upcoming(career: &Career, days: i64) -> Option<Fixture> {
    let today = career.date;
    let club = career.club_id;
    career.season.fixtures.iter().find(|f| f.result.is_none() && (f.home == club || f.away == club) && today.days_until(f.date) == days).cloned()
}

fn opponent(career: &Career, f: &Fixture) -> Id {
    if f.home == career.club_id {
        f.away
    } else {
        f.home
    }
}

fn name(world: &World, id: Id) -> String {
    world.player(id).map(|p| p.person.full_name()).unwrap_or_default()
}

fn names(world: &World, ids: &[Id]) -> String {
    ids.iter().map(|i| name(world, *i)).collect::<Vec<_>>().join(", ")
}

/// Adds to the changes for a fixture.
pub(crate) fn set_lineup(world: &World, career: &mut Career, fixture: u32, rest: &[Id], start: &[Id], keeper: Option<Id>) -> Result<String, String> {
    let f = career.fixture(fixture).cloned().ok_or("that match is gone")?;
    if f.result.is_some() {
        return Err("that match has been played".into());
    }
    let i = match career.duties.lineups.iter().position(|l| l.fixture == fixture) {
        Some(i) => i,
        None => {
            career.duties.lineups.push(Lineup { fixture, date: f.date, rest: vec![], start: vec![], keeper: None });
            career.duties.lineups.len() - 1
        }
    };
    let l = &mut career.duties.lineups[i];
    for id in rest {
        if !l.rest.contains(id) {
            l.rest.push(*id);
        }
        l.start.retain(|x| x != id);
    }
    for id in start {
        if !l.start.contains(id) {
            l.start.push(*id);
        }
        l.rest.retain(|x| x != id);
    }
    if keeper.is_some() {
        l.keeper = keeper;
    }
    let mut parts = Vec::new();
    if !rest.is_empty() {
        parts.push(format!("rested: {}", names(world, rest)));
    }
    if !start.is_empty() {
        parts.push(format!("starting: {}", names(world, start)));
    }
    if let Some(k) = keeper {
        parts.push(format!("in goal: {}", name(world, k)));
    }
    Ok(format!("For the match on {}, {}.", f.date, parts.join("; ")))
}

/// Applies the match-day changes to a selection: rested players out, the
/// chosen keeper in goal, promised players in the side.
pub fn apply_lineup(world: &World, career: &Career, club: Id, slots: &[crate::tactics::Slot], starters: &mut [Option<Id>], bench: &mut Vec<Id>) {
    let Some(l) = lineup_today(career, club) else { return };
    let ok = |id: Id| world.player(id).is_some_and(|p| p.club_id == Some(club) && sheets::available_for_senior(career, p));
    let rating =
        |id: Id, pos: Position| world.player(id).map(|p| crate::tactics::slot_rating(p, pos) * (0.6 + 0.4 * sheets::condition(career, id))).unwrap_or(0.0);
    // Rested players out: the best one on the bench (or anyone free) takes the slot.
    for k in 0..starters.len() {
        let Some(id) = starters[k] else { continue };
        if !l.rest.contains(&id) {
            continue;
        }
        let pos = slots[k].position;
        let used: Vec<Id> = starters.iter().flatten().copied().collect();
        let pick = bench
            .iter()
            .copied()
            .chain(world.squad(club).filter(|p| p.squad == SquadRole::Senior).map(|p| p.id))
            .filter(|c| !used.contains(c) && !l.rest.contains(c) && ok(*c))
            .filter(|c| (pos == Position::GK) == world.player(*c).is_some_and(|p| p.position == Position::GK))
            .max_by(|a, b| rating(*a, pos).total_cmp(&rating(*b, pos)));
        if let Some(p) = pick {
            starters[k] = Some(p);
            bench.retain(|x| *x != p);
        }
    }
    bench.retain(|x| !l.rest.contains(x));
    // The chosen goalkeeper.
    if let Some(gk) = l.keeper.filter(|g| ok(*g) && !l.rest.contains(g)) {
        if let Some(k) = slots.iter().position(|s| s.position == Position::GK) {
            if starters[k] != Some(gk) {
                if let Some(old) = starters[k] {
                    bench.retain(|x| *x != gk);
                    if !bench.contains(&old) {
                        bench.insert(0, old);
                    }
                }
                starters[k] = Some(gk);
            }
        }
    }
    // Promised players start, in the slot that suits them best.
    for &id in &l.start {
        if starters.contains(&Some(id)) || !ok(id) {
            continue;
        }
        let Some(p) = world.player(id) else { continue };
        let target = (0..starters.len())
            .filter(|&k| slots[k].position != Position::GK && (p.position != Position::GK))
            .filter(|&k| !starters[k].is_some_and(|x| l.start.contains(&x)))
            .max_by(|&a, &b| {
                let gain = |k: usize| rating(id, slots[k].position) - starters[k].map(|x| rating(x, slots[k].position)).unwrap_or(0.0);
                gain(a).total_cmp(&gain(b))
            });
        if let Some(k) = target {
            if let Some(old) = starters[k] {
                bench.retain(|x| *x != id);
                if !bench.contains(&old) {
                    bench.insert(0, old);
                }
            }
            starters[k] = Some(id);
        }
    }
    bench.truncate(crate::tactics::BENCH_SIZE());
    // When team selection is delegated to a weak staff member, they can
    // misjudge close calls and swap a fringe squad member into one outfield spot.
    if delegated(career, Duty::TeamSelection) {
        let comp = super::competence(world, career, Duty::TeamSelection, super::holder(career, Duty::TeamSelection)).unwrap_or(50);
        if comp < 55 {
            let roll = crate::rng::hash_str(&format!("{}-sel-{}-{}", career.seed, club, career.date.to_days()));
            let chance = (55 - comp) as u64 * 8; // up to ~32% at comp 15
            if (roll % 1000) < chance {
                let bench_pick = bench
                    .iter()
                    .copied()
                    .find(|&id| ok(id) && world.player(id).is_some_and(|p| p.position != Position::GK));
                if let Some(sub_id) = bench_pick {
                    if let Some(sub_p) = world.player(sub_id) {
                        if let Some(k) = (0..starters.len()).find(|&k| {
                            slots[k].position == sub_p.position
                                && starters[k].is_some_and(|sid| sid != sub_id && !l.start.contains(&sid))
                        }) {
                            if let Some(old) = starters[k] {
                                starters[k] = Some(sub_id);
                                bench.retain(|x| *x != sub_id);
                                bench.insert(0, old);
                                bench.truncate(crate::tactics::BENCH_SIZE());
                            }
                        }
                    }
                }
            }
        }
    }
}

/// The bench's jobs during the player's matches, from the duties.
pub fn touchline(world: &World, career: &Career, club: Id) -> Option<Touchline> {
    if !career.manages(club) {
        return None;
    }
    let subs = delegated(career, Duty::MatchSubs);
    let shouts = delegated(career, Duty::Shouts);
    let talks = delegated(career, Duty::TeamTalks) && profile::on(career, Duty::TeamTalks, "half_time");
    if !subs && !shouts && !talks {
        return None;
    }
    // The person in charge of substitutions speaks for the bench.
    let lead = [Duty::MatchSubs, Duty::Shouts, Duty::TeamTalks].into_iter().find(|d| delegated(career, *d)).unwrap_or(Duty::MatchSubs);
    let h = holder(career, lead);
    let who = match h {
        Holder::Staff { id } => world.staff.iter().find(|s| s.id == id).map(|s| s.person.full_name()).unwrap_or_else(|| "The bench".into()),
        _ => "The bench".into(),
    };
    let skill = |d: Duty| competence(world, career, d, holder(career, d)).unwrap_or(50);
    let o = |k: &str| profile::opt(career, Duty::MatchSubs, k);
    Some(Touchline {
        who,
        skill: if subs { skill(Duty::MatchSubs) } else { skill(lead) },
        subs,
        from_minute: o("from_minute") as u8,
        tired_below: o("tired_below") as u8,
        max_subs: o("max_subs") as u8,
        keep_one: o("keep_one") != 0,
        boldness: profile::risk(career, Duty::MatchSubs).sign(),
        protect: Vec::new(),
        shouts,
        talks,
    })
}

/// Keeps settings that live on other screens in step with the duties.
pub(crate) fn sync_settings(_world: &World, career: &mut Career) {
    // The analyst setting opposition instructions is the tactics lab's
    // "hand opposition instructions to the analyst".
    if super::sets(career, Duty::OppositionReports) {
        let want = delegated(career, Duty::OppositionReports) && profile::on(career, Duty::OppositionReports, "orders");
        if want {
            career.tactics_lab.delegate_opposition = true;
            career.tactics_lab.club_id = Some(career.club_id);
        } else if career.duties.done.remove("opposition-orders") {
            career.tactics_lab.delegate_opposition = false;
        }
        if want {
            career.duties.done.insert("opposition-orders".into());
        }
    }
}

// ------------------------------------------------------------ daily work

pub(crate) fn daily(world: &mut World, career: &mut Career) {
    if !career.seat.manager {
        return;
    }
    if let Some(f) = upcoming(career, 1) {
        if delegated(career, Duty::Rotation) {
            rotation(world, career, &f);
        }
        if delegated(career, Duty::Goalkeeper) {
            goalkeeper(world, career, &f);
        }
    }
    if delegated(career, Duty::PressConferences) {
        press(world, career);
    }
    if delegated(career, Duty::TeamTalks) && profile::on(career, Duty::TeamTalks, "after") {
        if let Some(id) = career.extra.matchday.awaiting {
            if career.fixture(id).is_some_and(|f| f.date < career.date) {
                talk_after(world, career);
            }
        }
    }
}

/// Before the player's match kicks off: the staff's pre-match talk.
pub fn before_kickoff(world: &mut World, career: &mut Career) {
    if !career.seat.manager || !delegated(career, Duty::TeamTalks) || !profile::on(career, Duty::TeamTalks, "before") {
        return;
    }
    let Some(f) = career.next_fixture().cloned() else { return };
    if f.date != career.date || f.kind == FixtureKind::Friendly || career.extra.matchday.talked_before == Some(f.id) {
        return;
    }
    let opp = opponent(career, &f);
    let rep = |id: Id| i32::from(world.club(id).map(|c| c.reputation).unwrap_or(40));
    let gap = rep(career.club_id) - rep(opp) + if f.home == career.club_id { 4 } else { -4 };
    use extra::matchday::Tone;
    let mut tone = match gap {
        g if g >= 12 => Tone::Demand,
        g if g <= -12 => Tone::NoPressure,
        g if g.abs() <= 4 => Tone::Encourage,
        _ => Tone::Calm,
    };
    let h = holder(career, Duty::TeamTalks);
    let who = holder_name(world, career, h);
    let wrong = super::slipped(world, career, Duty::TeamTalks, &format!("talk-{}", f.id));
    if wrong {
        tone = if tone == Tone::Demand { Tone::NoPressure } else { Tone::Demand };
    }
    // The talk is the club's: it counts as given, in the staff member's words.
    let seat = career.seat.manager;
    match extra::matchday::talk(world, career, true, tone) {
        Ok(text) => {
            log(career, Duty::TeamTalks, &who, format!("Gave the team talk before the match: {text}"));
            if wrong {
                profile::record(world, career, Duty::TeamTalks, h, &who, "struck the wrong note in the team talk before the match.".into(), 0);
            } else {
                profile::earned(world, career, h);
            }
        }
        Err(e) if seat => log(career, Duty::TeamTalks, &who, format!("Could not give the team talk: {e}")),
        Err(_) => {}
    }
}

fn talk_after(world: &mut World, career: &mut Career) {
    let Some(id) = career.extra.matchday.awaiting else { return };
    let Some(f) = career.fixture(id).cloned() else { return };
    let Some(r) = f.result.as_ref() else { return };
    let (gf, ga) = if f.home == career.club_id { (r.home_goals, r.away_goals) } else { (r.away_goals, r.home_goals) };
    use extra::matchday::Tone;
    let tone = match gf.cmp(&ga) {
        std::cmp::Ordering::Greater => Tone::Praise,
        std::cmp::Ordering::Equal => Tone::Encourage,
        std::cmp::Ordering::Less => Tone::Calm,
    };
    let who = holder_name(world, career, holder(career, Duty::TeamTalks));
    if let Ok(text) = extra::matchday::talk(world, career, false, tone) {
        log(career, Duty::TeamTalks, &who, format!("Spoke to the players after the match: {text}"));
    }
}

fn press(world: &World, career: &mut Career) {
    let Some(fid) = career.talk.press_due else { return };
    let Some(f) = career.fixture(fid).cloned() else { return };
    career.talk.press_due = None;
    let h = holder(career, Duty::PressConferences);
    let who = holder_name(world, career, h);
    let opp = world.club(opponent(career, &f)).map(|c| c.short_name.clone()).unwrap_or_default();
    let slip = super::slipped(world, career, Duty::PressConferences, &format!("press-{fid}"));
    if slip {
        crate::career::news::club_story(
            world,
            career,
            crate::career::news::Category::Press,
            "Assistant's words raise eyebrows",
            &format!("{who}, standing in for the manager after the {opp} game, said more than the club would have liked."),
            35,
        );
        profile::record(world, career, Duty::PressConferences, h, &who, format!("said too much to the press after the {opp} game."), 0);
    } else {
        log(career, Duty::PressConferences, &who, format!("Took the press conference after the {opp} game and kept it calm."));
        profile::earned(world, career, h);
    }
}

fn is_league(f: &Fixture) -> bool {
    f.kind == FixtureKind::League
}

/// An early cup round, or a league game with nothing riding on it.
fn low_stakes(career: &Career, f: &Fixture) -> bool {
    if f.kind == FixtureKind::Cup {
        let n = f.round_name.to_lowercase();
        return !(n.contains("final") || n.contains("semi"));
    }
    if !is_league(f) {
        return false;
    }
    let table = career.table(f.competition_id);
    let n = table.len();
    let Some(me) = table.iter().position(|r| r.club_id == career.club_id) else { return false };
    if n < 8 {
        return false;
    }
    let left = career
        .season
        .fixtures
        .iter()
        .filter(|x| x.competition_id == f.competition_id && x.result.is_none() && (x.home == career.club_id || x.away == career.club_id))
        .count() as i32;
    let pts = |i: usize| i32::from(table[i].points);
    let mine = pts(me);
    // Safe from the bottom three and out of reach of the top four.
    mine - pts(n - 3) > 3 * left && pts(3) - mine > 3 * left
}

fn rotation(world: &mut World, career: &mut Career, f: &Fixture) {
    let club = career.club_id;
    if career.duties.done.contains(&format!("rotation-{}", f.id)) {
        return;
    }
    let Some(tactic) = career.clubs.get(&club).map(|c| c.tactic.clone()) else { return };
    let squad: Vec<&Player> = world.squad(club).collect();
    let sel = crate::tactics::auto_select_slots(
        &tactic.slots(),
        &squad,
        |id| squad.iter().find(|p| p.id == id).is_some_and(|p| sheets::available_for_senior(career, p)),
        |id| sheets::condition(career, id),
    );
    let starters: Vec<Id> = if tactic.auto_select || tactic.lineup.len() != sel.starters.len() {
        sel.starters.iter().flatten().copied().collect()
    } else {
        tactic
            .lineup
            .iter()
            .flatten()
            .copied()
            .filter(|id| squad.iter().find(|p| p.id == *id).is_some_and(|p| sheets::available_for_senior(career, p)))
            .collect()
    };
    let shift = REST_SHIFT();
    let line = profile::opt(career, Duty::Rotation, "rest_below") as f32 / 100.0
        + match profile::risk(career, Duty::Rotation) {
            profile::Risk::Cautious => shift.0,
            profile::Risk::Balanced => 0.0,
            profile::Risk::Bold => shift.1,
        };
    let mut rest: Vec<(Id, String)> = Vec::new();
    for &id in &starters {
        if world.player(id).is_some_and(|p| p.position == Position::GK) {
            continue;
        }
        let cond = sheets::condition(career, id);
        let worn = [crate::pds::Kind::Burnout, crate::pds::Kind::Hungover, crate::pds::Kind::FearOfInjury]
            .into_iter()
            .find(|k| crate::career::pds::has(career, id, *k));
        if cond < line {
            rest.push((id, format!("{} is at {:.0}% condition", name(world, id), cond * 100.0)));
        } else if let Some(k) = worn {
            rest.push((id, format!("{} is {}", name(world, id), crate::pds::def(k).name.to_lowercase())));
        } else if career.duties.easing.contains_key(&id) {
            rest.push((id, format!("{} is being eased back after injury", name(world, id))));
        }
    }
    let cup_changes = profile::opt(career, Duty::Rotation, "cup_changes") as usize;
    if low_stakes(career, f) && cup_changes > 0 {
        let mut loaded: Vec<(Id, f32)> = starters
            .iter()
            .filter(|id| !rest.iter().any(|(r, _)| r == *id) && world.player(**id).is_some_and(|p| p.position != Position::GK))
            .filter_map(|id| career.training.players.get(id).map(|t| (*id, if t.chronic > 0.05 { t.acute / t.chronic } else { 1.0 })))
            .collect();
        loaded.sort_by(|a, b| b.1.total_cmp(&a.1));
        let what = if f.kind == FixtureKind::Cup { "the cup tie" } else { "a game with nothing riding on it" };
        for (id, ratio) in loaded.into_iter().take(cup_changes) {
            let why = if ratio > LOAD_RATIO() { "has played a lot lately" } else { "can be spared" };
            rest.push((id, format!("{} {why}, and it is {what}", name(world, id))));
        }
    }
    if rest.is_empty() {
        return;
    }
    career.duties.done.insert(format!("rotation-{}", f.id));
    let opp = world.club(opponent(career, f)).map(|c| c.short_name.clone()).unwrap_or_default();
    let ids: Vec<Id> = rest.iter().map(|(i, _)| *i).collect();
    let title = format!("Rest {} against {opp}", names(world, &ids));
    let detail = format!("For {} on {}: {}.", f.round_name, f.date, rest.iter().map(|(_, w)| w.clone()).collect::<Vec<_>>().join("; "));
    // A mistake: the fittest regular sits out instead of the first tired one.
    let fittest = starters
        .iter()
        .filter(|id| !ids.contains(id) && world.player(**id).is_some_and(|p| p.position != Position::GK))
        .max_by(|a, b| sheets::condition(career, **a).total_cmp(&sheets::condition(career, **b)))
        .copied();
    let mut job = Job::new(Duty::Rotation, title, detail, Action::Lineup { fixture: f.id, rest: ids.clone(), start: vec![], keeper: None });
    if let Some(fit) = fittest {
        let mut wrong = ids.clone();
        wrong[0] = fit;
        job = job.slip(
            Action::Lineup { fixture: f.id, rest: wrong, start: vec![], keeper: None },
            format!("rested {} against {opp} instead of {}, who was the one who needed it.", name(world, fit), name(world, ids[0])),
            0,
        );
    }
    super::act_job(world, career, job);
}

fn goalkeeper(world: &mut World, career: &mut Career, f: &Fixture) {
    let club = career.club_id;
    if career.duties.done.contains(&format!("keeper-{}", f.id)) {
        return;
    }
    let mut keepers: Vec<(Id, f32)> = world
        .squad(club)
        .filter(|p| p.position == Position::GK && p.squad == SquadRole::Senior && sheets::available_for_senior(career, p))
        .map(|p| {
            let form = crate::career::pds::has(career, p.id, crate::pds::Kind::OnSong) as u8 as f32 * 3.0
                - crate::career::pds::has(career, p.id, crate::pds::Kind::Rattled) as u8 as f32 * 3.0;
            let mood = f32::from(career.talk.mood(p.id)) / 25.0;
            (p.id, crate::tactics::slot_rating(p, Position::GK) * (0.6 + 0.4 * sheets::condition(career, p.id)) + form + mood)
        })
        .collect();
    if keepers.len() < 2 {
        return;
    }
    keepers.sort_by(|a, b| b.1.total_cmp(&a.1));
    let Some(tactic) = career.clubs.get(&club).map(|c| c.tactic.clone()) else { return };
    let slots = tactic.slots();
    let gk_slot = slots.iter().position(|s| s.position == Position::GK);
    let squad: Vec<&Player> = world.squad(club).collect();
    let sel = crate::tactics::auto_select_slots(
        &slots,
        &squad,
        |id| squad.iter().find(|p| p.id == id).is_some_and(|p| sheets::available_for_senior(career, p)),
        |id| sheets::condition(career, id),
    );
    let playing = gk_slot.and_then(|k| if !tactic.auto_select && tactic.lineup.len() == slots.len() { tactic.lineup[k] } else { sel.starters[k] });
    let best = keepers[0].0;
    if playing == Some(best) {
        return;
    }
    career.duties.done.insert(format!("keeper-{}", f.id));
    let second = keepers[1].0;
    let title = format!("Start {} in goal", name(world, best));
    let detail = format!(
        "For {} on {}: {} is in better form and condition than {}.",
        f.round_name,
        f.date,
        name(world, best),
        playing.map(|p| name(world, p)).unwrap_or_else(|| "the other keepers".into())
    );
    let job = Job::new(Duty::Goalkeeper, title, detail, Action::Lineup { fixture: f.id, rest: vec![], start: vec![], keeper: Some(best) }).slip(
        Action::Lineup { fixture: f.id, rest: vec![], start: vec![], keeper: Some(second) },
        format!("picked {} in goal when {} was the better choice.", name(world, second), name(world, best)),
        0,
    );
    super::act_job(world, career, job);
}

/// Takers chosen by the set-piece duty (and routines for the opponent).
pub(crate) fn set_takers(world: &World, career: &mut Career, takers: &SetPieceTakers, routines: Option<&SetPieces>) -> Result<String, String> {
    let club = career.club_id;
    let cs = career.clubs.get_mut(&club).ok_or("no club")?;
    let captain = cs.tactic.takers.captain;
    let mut t = takers.clone();
    t.captain = captain;
    cs.tactic.takers = t.clone();
    if let Some(r) = routines {
        cs.tactic.set_pieces = r.clone();
    }
    let n = |id: Option<Id>| id.map(|i| name(world, i)).unwrap_or_else(|| "-".into());
    Ok(format!("Corners {}, free kicks {}, penalties {}.", n(t.corners), n(t.free_kicks), names(world, &t.penalty_order)))
}

/// Routines for the next opponent, worked out like a set-piece coach would.
pub(crate) fn routines_for(world: &World, career: &Career) -> Option<SetPieces> {
    if !career.seat.manager || !delegated(career, Duty::SetPieces) || !profile::on(career, Duty::SetPieces, "routines") {
        return None;
    }
    let club = career.club_id;
    let tactic = career.clubs.get(&club).map(|c| c.tactic.clone())?;
    let slots = tactic.slots();
    let squad: Vec<&Player> = world.squad(club).collect();
    let sel = crate::tactics::auto_select_slots(
        &slots,
        &squad,
        |id| squad.iter().find(|p| p.id == id).is_some_and(|p| sheets::available_for_senior(career, p)),
        |id| sheets::condition(career, id),
    );
    let eleven: Vec<(crate::tactics::Slot, &Player)> =
        sel.starters.iter().zip(&slots).filter_map(|(id, s)| id.and_then(|i| world.player(i)).map(|p| (*s, p))).collect();
    let ids: Vec<Id> = eleven.iter().map(|(_, p)| p.id).collect();
    let k_of = |id: Id| ids.iter().position(|x| *x == id).map(|k| k as u8);
    let used: Vec<crate::tactics::Slot> = eleven.iter().map(|(s, _)| *s).collect();
    let (mut sp, _, _) = crate::career::tactics_lab::recommend(&eleven, &used, &k_of);
    let comp = super::competence(world, career, Duty::SetPieces, super::holder(career, Duty::SetPieces)).unwrap_or(50);
    if comp < 45 {
        sp.routines.truncate(1);
    } else if comp < 60 {
        sp.routines.truncate(3);
    }
    Some(sp)
}

pub(crate) fn apply_tweak(career: &mut Career, tweak: &Tweak) -> Result<String, String> {
    let cs = career.clubs.get_mut(&career.club_id).ok_or("no club")?;
    let ins = &mut cs.tactic.instructions;
    let field = match tweak.field.as_str() {
        "mentality" => &mut ins.mentality,
        "pressing" => &mut ins.pressing,
        "line_height" => &mut ins.line_height,
        "tempo" => &mut ins.tempo,
        "width" => &mut ins.width,
        "directness" => &mut ins.directness,
        _ => return Err("unknown instruction".into()),
    };
    let before = *field;
    *field = (i16::from(*field) + i16::from(tweak.delta)).clamp(0, 100) as u8;
    let after = *field;
    *career.duties.drift.entry(tweak.field.clone()).or_insert(0) += i16::from(after) - i16::from(before);
    Ok(format!("Changed to {} ({} to {}).", tweak.label(), before, after))
}

/// The analyst's look back at the player's match, with one change.
pub(crate) fn after_match(world: &mut World, career: &mut Career, f: &Fixture, outcome: &crate::matchsim::MatchOutcome) {
    if !career.seat.manager || f.kind == FixtureKind::Friendly || !delegated(career, Duty::MatchReview) {
        return;
    }
    let side = usize::from(f.away == career.club_id);
    let (us, them) = (&outcome.stats[side], &outcome.stats[1 - side]);
    let (gf, ga) = if side == 0 { (outcome.home_goals, outcome.away_goals) } else { (outcome.away_goals, outcome.home_goals) };
    let opp = world.club(opponent(career, f)).map(|c| c.short_name.clone()).unwrap_or_default();
    let h = holder(career, Duty::MatchReview);
    let skill = competence(world, career, Duty::MatchReview, h).unwrap_or(50);
    let step = TWEAK_STEP() as i8;
    let mut lines = vec![format!(
        "{gf}-{ga} against {opp}. Shots {}-{} ({} on target to {}), expected goals {:.1} to {:.1}, possession {:.0}%.",
        us.shots, them.shots, us.on_target, them.on_target, us.xg, them.xg, us.possession
    )];
    // What the numbers say, and one change.
    let (read, tweak) = if them.xg > us.xg + 0.8 && them.shots > us.shots + 5 {
        ("They made more and better chances than we did; we were too open.", Tweak { field: "line_height".into(), delta: -step })
    } else if us.possession > 58.0 && us.xg < 1.0 {
        ("Plenty of the ball but too little in front of goal: we were slow to get it forward.", Tweak { field: "tempo".into(), delta: step })
    } else if us.possession < 42.0 && them.passes > us.passes + 150 {
        ("They had the ball for long spells and we chased it.", Tweak { field: "pressing".into(), delta: step })
    } else if gf < ga && us.xg >= them.xg {
        ("We created enough to win it; the finishing let us down, not the plan.", Tweak { field: "directness".into(), delta: -step / 2 })
    } else if gf > ga && us.xg > them.xg + 0.5 {
        let who = holder_name(world, career, h);
        log(career, Duty::MatchReview, &who, format!("Reviewed the {opp} game: a deserved win, so no changes."));
        return;
    } else {
        ("An even game on the numbers. A little more width could open the next one up.", Tweak { field: "width".into(), delta: step / 2 })
    };
    lines.push(read.to_string());
    let moved = career.duties.drift.get(&tweak.field).copied().unwrap_or(0);
    if (moved + i16::from(tweak.delta)).abs() > MAX_DRIFT() {
        let who = holder_name(world, career, h);
        log(career, Duty::MatchReview, &who, format!("Reviewed the {opp} game: {read} I have already moved that as far from your plan as I would go."));
        return;
    }
    if skill < 45 {
        lines.push("(The analysis is rough: a better analyst would see more.)".into());
    }
    let title = format!("After {opp}: {}", tweak.label());
    let detail = lines.join(" ");
    log(career, Duty::MatchReview, &holder_name(world, career, h), format!("Reviewed the {opp} game: {read}"));
    let wrong = Tweak { field: tweak.field.clone(), delta: -tweak.delta };
    let job = Job::new(Duty::MatchReview, title, detail, Action::Tweak { tweak: tweak.clone() }).slip(
        Action::Tweak { tweak: wrong.clone() },
        format!("read the {opp} game wrong and changed the tactics to {} when it needed the opposite.", wrong.label()),
        0,
    );
    super::act_job(world, career, job);
}
