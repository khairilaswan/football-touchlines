//! The performance analyst on the bench: live match numbers for both teams,
//! straight from the match engine, and more of them the better the analyst.
//!
//! Everyone else on the bench sees the game with their own eyes: the score,
//! shots, rough possession and who looks tired. Asked for detailed numbers
//! (passes, touches, xG, distance...), they point the manager to the
//! analyst; at a club with no analyst they say so, and a strong-minded coach
//! asks the club to hire one.
//!
//! Every number here comes from the engine's own record of the match
//! ([`crate::matchsim::analysis`] and the live team stats): nothing is
//! estimated or made up. The switches and skill levels are in Developer
//! Studio (AI words > Bench: match numbers).

use super::live::LiveSession;
use super::Career;
use crate::model::{Id, StaffRole, World};
use crate::talk::Who;

crate::knobs! {
    KNOBS in "bench_analyst", group "ai", section "Bench: match numbers";
    /// 1 = the performance analyst on the bench reads out live numbers for both teams (passes, possession, xG, touches...), more the better he is; 0 = he only sees what the other staff see.
    pub ANALYST_STATS_ON: u8 = 1 => [0, 1];
    /// Analyst skill (data attributes, 1 to 100) needed for the second level of detail: territory, tackles, top passers, momentum, distance.
    pub TIER2_SKILL: u8 = 55 => [1, 100];
    /// Analyst skill needed for the full picture: pressing numbers, pass directions, key and progressive passes, passing links.
    pub TIER3_SKILL: u8 = 72 => [1, 100];
    /// Skill bonus for a head of performance analysis over an analyst.
    pub HEAD_BONUS: u8 = 5 => [0, 20];
    /// 1 = other staff asked for detailed numbers point the manager to the analyst (or say the club has none); 0 = off.
    pub REFER_ON: u8 = 1 => [0, 1];
    /// 1 = with no analyst at the club, a strong-minded coach asks the club to hire one (a request in the inbox, at most once in three weeks); 0 = off.
    pub DEMAND_ON: u8 = 1 => [0, 1];
    /// How strong-minded (self-confidence or independence, 1 to 100) a coach must be to demand an analyst rather than just suggest one.
    pub DEMAND_MIN: u8 = 60 => [1, 100];
}

/// Whether a role is a performance analyst.
pub fn is_analyst(role: StaffRole) -> bool {
    matches!(role, StaffRole::Analyst | StaffRole::HeadPerformanceAnalyst)
}

fn v(x: u8) -> u16 {
    if x == 0 {
        50
    } else {
        u16::from(x)
    }
}

/// How good an analyst is with match data (1 to 100): his data attributes,
/// or his tactical eye and judgement in older saves without them.
pub fn skill(world: &World, staff: Id) -> u8 {
    let Some(s) = world.staff.iter().find(|s| s.id == staff) else { return 0 };
    let a = &s.attributes;
    let data = [a.analysing_data, a.judging_team_data, a.judging_player_data, a.presenting_data];
    let base = if data.iter().all(|x| *x == 0) { (v(a.tactical) + v(a.judging_ability)) / 2 } else { data.iter().map(|x| u16::from(*x)).sum::<u16>() / 4 };
    let bonus = if s.role == StaffRole::HeadPerformanceAnalyst { u16::from(HEAD_BONUS()) } else { 0 };
    (base + bonus).clamp(1, 100) as u8
}

/// Level of detail an analyst gives: 1 the basics, 2 more, 3 everything.
pub fn tier(skill: u8) -> u8 {
    if skill >= TIER3_SKILL() {
        3
    } else if skill >= TIER2_SKILL() {
        2
    } else {
        1
    }
}

/// The analyst sitting on the bench, if the club has one.
pub fn on_bench(world: &World, career: &Career) -> Option<Id> {
    super::bench::staff_on_bench(world, career).into_iter().find(|(_, r)| is_analyst(*r)).map(|(id, _)| id)
}

/// Whether the club has any performance analyst.
pub fn club_has_one(world: &World, career: &Career) -> bool {
    world.club_staff(career.club_id).any(|s| is_analyst(s.role))
}

/// True when the manager asks for numbers beyond what the eye can see.
pub fn wants_detail(text: &str) -> bool {
    let t = format!(" {} ", text.to_lowercase());
    [
        "stat",
        "number",
        " data",
        "pass",
        "touches",
        " xg",
        "expected goal",
        "tackle",
        "intercept",
        "distance",
        " km",
        "covered",
        "sprint",
        "heat map",
        "heatmap",
        "completion",
        "percentage",
        "turnover",
        "progressive",
        "key pass",
        "dribble",
        "ppda",
        "how many",
        "most possession",
        "most of the ball",
        "the ball most",
        "most touches",
        "territory",
        "field tilt",
        "breakdown",
    ]
    .iter()
    .any(|w| t.contains(w))
}

fn short(world: &World, career: &Career, id: Id) -> String {
    let n = crate::talk::name(world, career, Who::Player(id));
    n.split_whitespace().last().unwrap_or(&n).to_string()
}

fn pct(part: f32, whole: f32) -> f32 {
    if whole <= 0.0 {
        0.0
    } else {
        (100.0 * part / whole).round()
    }
}

/// The analyst's live numbers for both teams, by his level of detail. Each
/// line is a plain fact from the engine.
pub fn match_numbers(world: &World, career: &Career, session: &LiveSession, staff: Id) -> Vec<String> {
    match_numbers_at(world, career, session, staff, None)
}

pub fn match_numbers_at(world: &World, career: &Career, session: &LiveSession, staff: Id, at_frame: Option<u32>) -> Vec<String> {
    if ANALYST_STATS_ON() == 0 {
        return Vec::new();
    }
    let snap = session.snapshot_at(at_frame);
    let side = session.side();
    if snap.minute < 3 {
        return vec!["it's too early for the numbers to mean anything yet".into()];
    }
    let level = tier(skill(world, staff));
    let (us, them) = (&snap.stats[side], &snap.stats[1 - side]);
    let view = session.analysis();
    let an = &view.analysis;
    let (we, they) = (side as u8, 1 - side as u8);
    let name = |id: Id| short(world, career, id);
    let poss_total = (us.possession + them.possession).max(0.0001);
    let mut out = vec![
        format!("possession: us {:.0}%, them {:.0}%", pct(us.possession, poss_total), pct(them.possession, poss_total)),
        format!("shots: us {} ({} on target), them {} ({} on target)", us.shots, us.on_target, them.shots, them.on_target),
        format!("expected goals: us {:.2}, them {:.2}", us.xg, them.xg),
        format!(
            "passes: us {} with {:.0}% completed, them {} with {:.0}% completed",
            us.passes,
            pct(f32::from(us.passes_completed), f32::from(us.passes)),
            them.passes,
            pct(f32::from(them.passes_completed), f32::from(them.passes))
        ),
        format!("corners: us {}, them {}; fouls: us {}, them {}", us.corners, them.corners, us.fouls, them.fouls),
    ];
    let most = |team: u8, key: fn(&crate::matchsim::analysis::PlayerAnalysis) -> f32| {
        an.players.iter().filter(|p| p.team == team).max_by(|a, b| key(a).total_cmp(&key(b))).filter(|p| key(p) > 0.0)
    };
    if let (Some(a), Some(b)) = (most(we, |p| f32::from(p.touches)), most(they, |p| f32::from(p.touches))) {
        out.push(format!("most on the ball: our {} with {} touches, their {} with {}", name(a.id), a.touches, name(b.id), b.touches));
    }
    if level >= 2 {
        out.push(format!("tackles: us {}, them {}; offsides: us {}, them {}", us.tackles, them.tackles, an.teams[side].offsides, an.teams[1 - side].offsides));
        let tilt_home = an.field_tilt;
        let tilt_us = if side == 0 { tilt_home } else { 100.0 - tilt_home };
        out.push(format!("territory: {tilt_us:.0}% of the time on the ball in a final third has been ours"));
        if let (Some(a), Some(b)) = (most(we, |p| f32::from(p.passes_completed)), most(they, |p| f32::from(p.passes_completed))) {
            out.push(format!("top passer: our {} ({} completed), their {} ({})", name(a.id), a.passes_completed, name(b.id), b.passes_completed));
        }
        if let Some(t) = most(they, |p| p.xg + 0.01 * f32::from(p.shots)) {
            if t.shots > 0 {
                out.push(format!("their biggest threat: {} with {} shots worth {:.2} xG", name(t.id), t.shots, t.xg));
            }
        }
        let recent: Vec<_> = an.minutes.iter().rev().take(10).collect();
        let (bu, bt) = recent.iter().fold((0.0f32, 0.0f32), |(u, t), m| (u + m.ball[side], t + m.ball[1 - side]));
        if bu + bt > 0.0 && recent.len() >= 5 {
            out.push(format!("last {} minutes: we've had {:.0}% of the ball", recent.len(), pct(bu, bu + bt)));
        }
        if let Some(r) = most(we, |p| p.distance) {
            out.push(format!("most ground covered: our {} at {:.1} km", name(r.id), r.distance / 1000.0));
        }
    }
    if level >= 3 {
        let (tu, tt) = (&an.teams[side], &an.teams[1 - side]);
        out.push(format!(
            "pressing: high turnovers us {}, them {}; won back within five seconds us {}, them {}",
            tu.high_turnovers, tt.high_turnovers, tu.counter_press_wins, tt.counter_press_wins
        ));
        let fwd = |t: &crate::matchsim::analysis::TeamAnalysis| pct(f32::from(t.directions[0]), f32::from(t.directions.iter().sum::<u16>()));
        out.push(format!("forward passes: {:.0}% of ours, {:.0}% of theirs; crosses us {}, them {}", fwd(tu), fwd(tt), tu.crosses, tt.crosses));
        if let Some(k) = most(we, |p| f32::from(p.key_passes)) {
            out.push(format!("our chance creator: {} with {} key passes", name(k.id), k.key_passes));
        }
        if let Some(k) = most(we, |p| f32::from(p.progressive)) {
            out.push(format!("most progressive passes for us: {} ({})", name(k.id), k.progressive));
        }
        if let Some(d) = most(they, |p| f32::from(p.dribbles)) {
            out.push(format!("their best dribbler today: {} ({} beaten)", name(d.id), d.dribbles));
        }
        if let Some((a, b, n)) = tt.network.iter().max_by_key(|(_, _, n)| *n) {
            out.push(format!("their main passing link: {} to {} ({} passes)", name(*a), name(*b), n));
        }
    }
    out
}

/// What someone who is not the analyst says when asked for detailed
/// numbers: ask the analyst, or the club has none (and a strong-minded
/// coach says the club needs one). Empty when the question is not detailed
/// or this is the analyst.
pub fn referral(world: &World, career: &Career, staff: Id, text: &str) -> Vec<String> {
    if REFER_ON() == 0 || !wants_detail(text) {
        return Vec::new();
    }
    let Some(s) = world.staff.iter().find(|s| s.id == staff) else { return Vec::new() };
    if is_analyst(s.role) {
        return Vec::new();
    }
    if let Some(a) = on_bench(world, career) {
        let n = crate::talk::name(world, career, Who::Staff(a));
        return vec![format!("detailed numbers like that are not what I watch; {n}, our analyst, is right here with the data, ask him")];
    }
    let mut out = vec!["the club has no performance analyst, so nobody on this bench has detailed numbers like that".to_string()];
    if demands(world, staff) {
        out.push("a club at this level needs a performance analyst; you should push the board to hire one".into());
    } else {
        out.push("it might be worth hiring an analyst for numbers like that".into());
    }
    out
}

/// Whether this staff member would demand an analyst (not just suggest one).
fn demands(world: &World, staff: Id) -> bool {
    let Some(s) = world.staff.iter().find(|s| s.id == staff) else { return false };
    let senior =
        matches!(s.role, StaffRole::AssistantManager | StaffRole::Coach | StaffRole::HeadOfSportsScience | StaffRole::FitnessCoach | StaffRole::SetPieceCoach);
    let p = &s.personality;
    senior && (v(p.self_confidence) >= u16::from(DEMAND_MIN()) || v(p.independence) >= u16::from(DEMAND_MIN()))
}

/// After a bench chat where detailed numbers were asked for and the club
/// has no analyst: a strong-minded coach asks the manager for a word about
/// hiring one (an ordinary request, not asked again for three weeks).
/// Returns true when a request was made.
pub fn ask_for_one(world: &World, career: &mut Career, staff: Id, text: &str) -> bool {
    if DEMAND_ON() == 0 || REFER_ON() == 0 || !wants_detail(text) || club_has_one(world, career) || !demands(world, staff) {
        return false;
    }
    use crate::talk::comms::{Method, Subject};
    let a = crate::talk::initiative::Ask::new(
        Who::Staff(staff),
        Subject::General,
        "We need a performance analyst. Nobody here can give you the numbers during a match.",
        "need-analyst".into(),
    )
    .days(7)
    .method(Method::FaceToFace);
    crate::talk::initiative::ask(world, career, a)
}

/// What a staff member on the bench adds to his own read of the game for
/// this question: the analyst's numbers (all of them for the AI, which picks
/// what fits; for the classic reply, the ones the question is about, or
/// the headline few), or someone else's pointer to the analyst.
pub fn for_question(world: &World, career: &Career, session: &LiveSession, staff: Id, text: &str, all: bool) -> Vec<String> {
    let Some(s) = world.staff.iter().find(|s| s.id == staff) else { return Vec::new() };
    if !is_analyst(s.role) {
        return referral(world, career, staff, text);
    }
    let numbers = match_numbers(world, career, session, staff);
    if all {
        return numbers;
    }
    let t = text.to_lowercase();
    let keys: &[(&[&str], &str)] = &[
        (&["possession", "ball"], "possession"),
        (&["shot", "chance"], "shots"),
        (&["xg", "expected"], "expected goals"),
        (&["pass"], "passes"),
        (&["corner", "foul"], "corners"),
        (&["touch", "most of the ball", "on the ball"], "most on the ball"),
        (&["tackle", "offside"], "tackles"),
        (&["territory", "tilt", "final third"], "territory"),
        (&["passer"], "top passer"),
        (&["threat", "danger"], "their biggest threat"),
        (&["momentum", "last few", "lately", "recent"], "last "),
        (&["distance", "run", "covered", "km"], "most ground"),
        (&["press", "turnover", "win it back"], "pressing"),
        (&["forward", "direct", "cross"], "forward passes"),
        (&["key pass", "creat"], "our chance creator"),
        (&["progress"], "most progressive"),
        (&["dribbl"], "their best dribbler"),
        (&["link", "combination", "network"], "their main passing link"),
    ];
    let wanted: Vec<&str> = keys.iter().filter(|(ws, _)| ws.iter().any(|w| t.contains(w))).map(|(_, k)| *k).collect();
    let mut out: Vec<String> = numbers.iter().filter(|n| wanted.iter().any(|k| n.starts_with(k))).cloned().collect();
    if out.is_empty() {
        out = numbers.into_iter().take(3).collect();
    }
    out.truncate(4);
    out
}
