//! The manager's tactical tools around the tactic itself: a log of matches
//! for comparison, set-piece routine records, opposition reports with the
//! assistant's suggested instructions, a review of the tactic (strengths,
//! weaknesses, role conflicts, uncovered space, match-ups), formation and
//! style recommendations, test matches against the next opponent, set-piece
//! advice from the coach, tactic import and export, and how players react
//! to the way they are used.
//!
//! Nothing here uses a language model: every report is worked out from the
//! squads, the tactics and what happened in matches.

use serde::{Deserialize, Serialize};

use super::{sheets, Career, Fixture};
use crate::date::Date;
use crate::matchsim::{engine, MatchAnalysis, MatchConditions, MatchOutcome, TeamSheet, Weather};
use crate::model::{Foot, Id, Player, Position, SquadRole, StaffRole, World};
use crate::tactics::roles::{default_role, role_rating};
use crate::tactics::{
    auto_select_slots, setpieces, slot_rating, styles, Behaviour, Delivery, Job, MarkJob, OppInstruction, Role, RoutineKind, SetPieceTakers, SetPieces,
    ShowFoot, Slot, Tactic, Task, ThrowStyle, FORMATIONS,
};
use Position::*;

const KEEP_MATCHES: usize = 38;

/// What the club keeps from its matches and tactical work.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct TacticsLab {
    /// The club's recent matches, newest last.
    pub matches: Vec<MatchSummary>,
    /// How each set-piece routine has done.
    pub routines: Vec<RoutineStat>,
    /// The assistant sets the opposition instructions before each match.
    pub delegate_opposition: bool,
    /// When a player last came with a tactical suggestion.
    pub last_suggestion: Option<Date>,
    /// The club the records belong to.
    pub club_id: Option<Id>,
}

/// One match, for comparing matches with each other.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct MatchSummary {
    pub date: Date,
    pub opponent_id: Id,
    pub opponent: String,
    pub home: bool,
    pub goals_for: u8,
    pub goals_against: u8,
    pub xg_for: f32,
    pub xg_against: f32,
    pub shots_for: u16,
    pub shots_against: u16,
    pub possession: f32,
    pub pass_pct: f32,
    pub formation: String,
    pub oop_formation: Option<String>,
    pub style: Option<String>,
    pub mentality: u8,
    /// Share of time with the ball in the final third, against the opponent's.
    pub field_tilt: Option<f32>,
    pub high_turnovers: Option<u16>,
    pub counter_press_wins: Option<u16>,
    pub crosses: Option<u16>,
    pub through_balls: Option<u16>,
    pub switches: Option<u16>,
    pub set_piece_goals: Option<u16>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct RoutineStat {
    pub name: String,
    pub used: u32,
    pub shots: u32,
    pub goals: u32,
}

/// Keeps a match the club played.
pub(crate) fn record_match(world: &World, career: &mut Career, fixture: &Fixture, sheet: &TeamSheet, outcome: &MatchOutcome, side: usize) {
    let club = career.club_id;
    if career.tactics_lab.club_id != Some(club) {
        career.tactics_lab = TacticsLab { club_id: Some(club), ..TacticsLab::default() };
    }
    let opp = if side == 0 { fixture.away } else { fixture.home };
    let (us, them) = (&outcome.stats[side], &outcome.stats[1 - side]);
    let tactic = career.clubs.get(&club).map(|c| c.tactic.clone());
    let a = outcome.analysis.as_deref();
    let ta = a.map(|a| &a.teams[side]);
    let tilt = a.map(|a| if side == 0 { a.field_tilt } else { 100.0 - a.field_tilt });
    let set_piece_goals = a.map(|a| a.set_pieces.iter().filter(|r| usize::from(r.team) == side && r.goal).count() as u16);
    let summary = MatchSummary {
        date: fixture.date,
        opponent_id: opp,
        opponent: world.club(opp).map(|c| c.short_name.clone()).unwrap_or_default(),
        home: side == 0,
        goals_for: if side == 0 { outcome.home_goals } else { outcome.away_goals },
        goals_against: if side == 0 { outcome.away_goals } else { outcome.home_goals },
        xg_for: us.xg,
        xg_against: them.xg,
        shots_for: us.shots,
        shots_against: them.shots,
        possession: us.possession,
        pass_pct: if us.passes > 0 { (f32::from(us.passes_completed) / f32::from(us.passes) * 100.0).round() } else { 0.0 },
        formation: sheet.formation.clone(),
        oop_formation: tactic.as_ref().and_then(|t| t.oop_formation.clone()),
        style: tactic.as_ref().and_then(|t| t.style.clone()),
        mentality: sheet.instructions.mentality,
        field_tilt: tilt,
        high_turnovers: ta.map(|t| t.high_turnovers),
        counter_press_wins: ta.map(|t| t.counter_press_wins),
        crosses: ta.map(|t| t.crosses),
        through_balls: ta.map(|t| t.through_balls),
        switches: ta.map(|t| t.switches),
        set_piece_goals,
    };
    let lab = &mut career.tactics_lab;
    lab.matches.push(summary);
    let n = lab.matches.len();
    if n > KEEP_MATCHES {
        lab.matches.drain(0..n - KEEP_MATCHES);
    }
    if let Some(a) = a {
        for (name, used, shots, goals) in a.routine_summary(side as u8) {
            match lab.routines.iter_mut().find(|r| r.name == name) {
                Some(r) => {
                    r.used += u32::from(used);
                    r.shots += u32::from(shots);
                    r.goals += u32::from(goals);
                }
                None => lab.routines.push(RoutineStat { name, used: u32::from(used), shots: u32::from(shots), goals: u32::from(goals) }),
            }
        }
    }
}

// ------------------------------------------------------------ opposition

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct DangerPlayer {
    pub id: Id,
    pub name: String,
    pub position: Position,
    pub ability: u8,
    pub reason: String,
}

/// The analyst's report on an opponent.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct OppositionReport {
    pub club_id: Id,
    pub name: String,
    pub formation: String,
    pub oop_formation: Option<String>,
    pub style: Option<String>,
    pub mentality: String,
    /// How they play, in a few lines.
    pub approach: Vec<String>,
    pub strengths: Vec<String>,
    pub weaknesses: Vec<String>,
    pub dangerous: Vec<DangerPlayer>,
    /// How they cope with being pressed.
    pub pressing: String,
    pub set_pieces: String,
    /// Last results, newest last: W, D or L.
    pub form: String,
    /// What the assistant would tell the players about them.
    pub suggested: Vec<OppInstruction>,
    /// The same, in words.
    pub advice: Vec<String>,
}

fn avg(players: &[&Player], f: impl Fn(&Player) -> u8) -> f32 {
    if players.is_empty() {
        return 60.0;
    }
    players.iter().map(|p| f32::from(f(p))).sum::<f32>() / players.len() as f32
}

fn weaker_foot(p: &Player) -> Option<ShowFoot> {
    let (l, r) = (p.left_foot, p.right_foot);
    if l == 0 || r == 0 || p.foot == Foot::Both || l.abs_diff(r) < 20 {
        return None;
    }
    Some(if l < r { ShowFoot::Left } else { ShowFoot::Right })
}

/// The expected eleven of a club for its next match, with their slots.
fn expected_eleven<'a>(world: &'a World, career: &Career, club: Id) -> (Tactic, Vec<(Slot, &'a Player)>) {
    let tactic = sheets::club_tactic(world, career, club);
    let sheet = sheets::build_sheet(world, career, club, false);
    let eleven = sheet.slots.iter().zip(&sheet.starters).filter_map(|(s, p)| world.player(p.id).map(|pl| (*s, pl))).collect();
    (tactic, eleven)
}

/// Best tactical advisor on the club's staff (Assistant Manager, Analyst, or Coach)
/// and their effective tactical reading quality (1..=100; 35 if unstaffed).
pub(crate) fn tactical_advisor(world: &World, club: Id) -> (Option<&crate::model::Staff>, u8) {
    let staff = world
        .club_staff(club)
        .filter(|s| matches!(s.role, StaffRole::AssistantManager | StaffRole::HeadPerformanceAnalyst | StaffRole::Analyst | StaffRole::Coach))
        .max_by_key(|s| {
            let base = (u16::from(s.attributes.tactical) + u16::from(s.attributes.analysing_data.max(s.attributes.judging_team_data))) / 2;
            let role_bonus: u16 = match s.role {
                StaffRole::HeadPerformanceAnalyst | StaffRole::Analyst => 4,
                StaffRole::AssistantManager => 3,
                _ => 0,
            };
            (base + role_bonus, s.attributes.tactical)
        });
    let quality = staff
        .map(|s| ((u16::from(s.attributes.tactical) + u16::from(s.attributes.analysing_data.max(s.attributes.judging_team_data))) / 2).clamp(15, 99) as u8)
        .unwrap_or(35);
    (staff, quality)
}

/// Deterministic perception error in `[-spread, +spread]` based on staff quality:
/// elite staff (`>= 75`) read cleanly; weaker staff introduce misjudgment.
fn staff_blur(seed: u64, tag: u64, quality: u8, max_spread: f32) -> f32 {
    if quality >= 75 {
        return 0.0;
    }
    let frac = f32::from(75 - quality) / 60.0;
    let h = crate::rng::hash_str(&format!("{seed}-staff-blur-{tag}"));
    let u = ((h % 10_000) as f32 / 10_000.0) * 2.0 - 1.0;
    u * max_spread * frac.clamp(0.0, 1.2)
}

/// The report on an opponent, from their squad, their manager's tactic and
/// their results, filtered through the tactical knowledge of the club's
/// assistant manager or analyst.
pub fn opposition_report(world: &World, career: &Career, opp: Id) -> Option<OppositionReport> {
    let club = world.club(opp)?;
    let (advisor, quality) = tactical_advisor(world, career.club_id);
    let advisor_id = advisor.map(|s| u64::from(s.id)).unwrap_or(0);
    let blur = |tag: u64| staff_blur(career.seed ^ u64::from(opp) ^ (advisor_id << 16), tag, quality, 12.0);
    let (tactic, eleven) = expected_eleven(world, career, opp);
    let at = |pos: &[Position]| -> Vec<&Player> { eleven.iter().filter(|(s, _)| pos.contains(&s.position)).map(|(_, p)| *p).collect() };
    let (cbs, fbs, mids, wide, fwds) = (at(&[CB]), at(&[LB, RB]), at(&[DM, CM, AM]), at(&[LW, RW]), at(&[ST]));
    let back: Vec<&Player> = eleven.iter().filter(|(s, _)| matches!(s.position, GK | CB)).map(|(_, p)| *p).collect();
    let i = &tactic.instructions;
    let mut approach = Vec::new();
    let mut strengths = Vec::new();
    let mut weaknesses = Vec::new();
    let mut advice = Vec::new();
    let mut suggested: Vec<OppInstruction> = Vec::new();

    if let Some(s) = advisor {
        if quality < 45 {
            approach.push(format!("Briefing by {} (limited tactical analysis — deeper patterns may be missed).", s.person.full_name()));
        }
    } else {
        approach.push("No assistant manager or analyst on staff: opposition notes are rough estimates.".into());
    }

    approach.push(format!(
        "{} in a {}{}, {}.",
        tactic.style.clone().unwrap_or_else(|| "A balanced approach".into()),
        tactic.formation,
        tactic.oop_formation.as_ref().filter(|o| **o != tactic.formation).map(|o| format!(" ({o} without the ball)")).unwrap_or_default(),
        crate::tactics::mentality_name(i.mentality).to_lowercase()
    ));
    if i.pressing >= 65 || i.engagement >= 70 {
        approach.push("They press high and hard.".into());
    } else if i.engagement <= 35 {
        approach.push("They sit in a low block and let you have the ball.".into());
    }
    if i.directness >= 65 {
        approach.push("They go long and early.".into());
    } else if i.directness <= 35 {
        approach.push("They keep the ball with short passes.".into());
    }
    if quality >= 45 {
        match i.focus {
            crate::tactics::Focus::Flanks | crate::tactics::Focus::Left | crate::tactics::Focus::Right => {
                approach.push("Most of their attacks come down the flanks.".into())
            }
            crate::tactics::Focus::Centre => approach.push("They attack through the middle.".into()),
            _ => {}
        }
        if i.on_win == crate::tactics::OnWin::Counter {
            approach.push("They break quickly when they win the ball.".into());
        }
    }
    if quality >= 50 {
        if let Some(n) = super::extra::tactics_plus::memory::note(world, career, opp) {
            approach.push(n);
        }
    }

    let cb_pace = (avg(&cbs, |p| p.attributes.pace) + blur(1)).clamp(20.0, 99.0);
    if cb_pace < 58.0 && !cbs.is_empty() {
        weaknesses.push(format!("Slow centre-backs (pace about {cb_pace:.0}): balls in behind will hurt them."));
        advice.push("Play passes into space for quick runners.".into());
    }
    let cb_air = (avg(&cbs, |p| ((u16::from(p.attributes.heading) + u16::from(p.attributes.jumping)) / 2) as u8) + blur(2)).clamp(20.0, 99.0);
    if cb_air < 58.0 && !cbs.is_empty() {
        weaknesses.push("Not strong in the air at the back: crosses are worth trying.".into());
    } else if cb_air > 72.0 {
        strengths.push("Commanding in the air at the back.".into());
        advice.push("Keep crosses low or work the ball into the box.".into());
    }
    let calm = (avg(&back, |p| ((u16::from(p.attributes.passing) + u16::from(p.attributes.first_touch) + u16::from(p.attributes.composure)) / 3) as u8) + blur(3))
        .clamp(20.0, 99.0);
    let pressing = if quality < 40 {
        "Hard to judge how well they handle a high press without sharper tactical analysis.".to_string()
    } else if calm < 58.0 {
        advice.push("Press their defenders and keeper: they give the ball away under pressure.".into());
        "Vulnerable: their keeper and centre-backs are not comfortable on the ball.".to_string()
    } else if calm > 70.0 {
        "Comfortable: they play through a press well. Pressing high risks being played around.".to_string()
    } else {
        "Average: pressing them will win the ball back sometimes.".to_string()
    };
    if i.line_height >= 65 {
        weaknesses.push("They play a high line, leaving space behind.".into());
    }
    let fwd_pace = (avg(&[fwds.clone(), wide.clone()].concat(), |p| p.attributes.pace) + blur(4)).clamp(20.0, 99.0);
    if fwd_pace > 74.0 {
        strengths.push(format!("Quick forwards (pace about {fwd_pace:.0}): a high line is a risk."));
        advice.push("Do not push the line too high.".into());
    }
    if (avg(&mids, |p| p.attributes.passing) + blur(5)) > 72.0 {
        strengths.push("Good passers in midfield who will keep the ball.".into());
    }
    let fb_def = (avg(&fbs, |p| ((u16::from(p.attributes.tackling) + u16::from(p.attributes.positioning)) / 2) as u8) + blur(6)).clamp(20.0, 99.0);
    if quality >= 50 && fb_def < 56.0 && !fbs.is_empty() {
        weaknesses.push("Full-backs who defend poorly: attack them one against one.".into());
    }
    if quality >= 60 && fbs.len() == 2 && avg(&fbs, |p| p.attributes.off_ball) > 68.0 && i.mentality >= 55 {
        weaknesses.push("Their full-backs push on, leaving space on the counter.".into());
    }
    if strengths.is_empty() {
        strengths.push("No standout strength.".into());
    }
    if weaknesses.is_empty() {
        weaknesses.push("No obvious weakness.".into());
    }

    // Dangerous players: the best attackers and creators, and this season's scorers.
    let mut dangerous: Vec<DangerPlayer> = eleven
        .iter()
        .filter(|(s, _)| s.position != GK)
        .map(|(s, p)| {
            let known = super::market::known_ability(world, career, p).0;
            let st = career.players.get(&p.id);
            let goals = st.map(|x| x.goals).unwrap_or(0);
            let assists = st.map(|x| x.assists).unwrap_or(0);
            let a = &p.attributes;
            let reason = if goals >= 4 {
                format!("{goals} goals this season")
            } else if assists >= 4 {
                format!("{assists} assists this season")
            } else if a.pace >= 80 {
                "very quick".into()
            } else if a.vision >= 78 {
                "the playmaker".into()
            } else if a.heading >= 78 && p.appearance.height_cm >= 186 {
                "dangerous in the air".into()
            } else if a.dribbling >= 78 {
                "a skilful dribbler".into()
            } else {
                format!("plays {:?}", s.position)
            };
            let score = i32::from(known) + 3 * i32::from(goals) + 2 * i32::from(assists) + if matches!(s.position, ST | AM | LW | RW) { 4 } else { 0 };
            (score, DangerPlayer { id: p.id, name: p.person.full_name(), position: s.position, ability: known, reason })
        })
        .collect::<Vec<_>>()
        .into_iter()
        .map(|(score, d)| (score, d))
        .collect::<std::collections::BTreeMap<_, _>>()
        .into_values()
        .rev()
        .take(3)
        .collect();
    dangerous.sort_by_key(|d| std::cmp::Reverse(d.ability));

    // Suggested opposition instructions — depth scales with tactical advisor skill.
    let danger_marks = if quality >= 55 { 2 } else { 1 };
    for d in dangerous.iter().take(danger_marks) {
        let Some(p) = world.player(d.id) else { continue };
        let mut o = OppInstruction { player: Some(p.id), tight: true, ..Default::default() };
        if quality >= 55 && p.attributes.dribbling >= 75 {
            o.tackle = -1;
        }
        if quality >= 50 && matches!(d.position, LW | RW | ST | AM) {
            o.show = weaker_foot(p).unwrap_or(ShowFoot::Default);
        }
        advice.push(format!("Stay tight to {} ({}).", d.name, d.reason));
        suggested.push(o);
    }
    if quality >= 55 {
        for p in &back {
            if p.attributes.first_touch < 55 && p.attributes.composure < 60 && p.position != GK {
                suggested.push(OppInstruction { player: Some(p.id), press: 1, ..Default::default() });
                advice.push(format!("Close down {} whenever he has it.", p.person.full_name()));
                break;
            }
        }
    }
    if quality >= 65 {
        for p in &wide {
            if suggested.iter().any(|o| o.player == Some(p.id)) {
                continue;
            }
            if let Some(f) = weaker_foot(p) {
                suggested.push(OppInstruction { player: Some(p.id), show: f, ..Default::default() });
                advice.push(format!("Show {} onto his weaker foot.", p.person.full_name()));
                break;
            }
        }
    }

    let tall = eleven.iter().filter(|(_, p)| p.appearance.height_cm >= 188 && p.attributes.heading >= 70).count();
    let deliverer = eleven.iter().map(|(_, p)| p.attributes.corners.max(p.attributes.free_kick_taking)).max().unwrap_or(50);
    let set_pieces = match (tall, deliverer) {
        (t, d) if t >= 3 && d >= 70 => "A real threat: several big headers and a good delivery. Mark the near post and their tallest men.".to_string(),
        (t, _) if t >= 3 => "Several big headers, but the delivery is ordinary.".to_string(),
        (_, d) if d >= 75 => "A dangerous taker: give away few free kicks around the box.".to_string(),
        _ => "Little threat from set pieces.".to_string(),
    };

    let mut results: Vec<(Date, char)> = career
        .season
        .fixtures
        .iter()
        .filter(|f| f.home == opp || f.away == opp)
        .filter_map(|f| {
            let r = f.result.as_ref()?;
            let (gf, ga) = if f.home == opp { (r.home_goals, r.away_goals) } else { (r.away_goals, r.home_goals) };
            Some((
                f.date,
                if gf > ga {
                    'W'
                } else if gf < ga {
                    'L'
                } else {
                    'D'
                },
            ))
        })
        .collect();
    results.sort_by_key(|r| r.0);
    let form: String = results.iter().rev().take(5).rev().map(|r| r.1).collect();

    Some(OppositionReport {
        club_id: opp,
        name: club.name.clone(),
        formation: tactic.formation.clone(),
        oop_formation: tactic.oop_formation.clone(),
        style: tactic.style.clone(),
        mentality: crate::tactics::mentality_name(i.mentality).to_string(),
        approach,
        strengths,
        weaknesses,
        dangerous,
        pressing,
        set_pieces,
        form,
        suggested,
        advice,
    })
}

/// The opposition instructions the assistant sets when the manager hands
/// them over: the report's suggestions.
pub(crate) fn delegated_opposition(world: &World, career: &Career, opp: Id) -> Vec<OppInstruction> {
    opposition_report(world, career, opp).map(|r| r.suggested).unwrap_or_default()
}

// ------------------------------------------------------------ the review

/// One of our players against the opponent they will face most.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Matchup {
    pub ours: String,
    pub our_position: Position,
    pub theirs: String,
    pub their_position: Position,
    /// Positive favours us.
    pub edge: i32,
    pub note: String,
}

/// A player unhappy with the role he is asked to play.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Disagreement {
    pub player: Id,
    pub name: String,
    pub role: Role,
    pub role_name: String,
    pub preferred: Option<Role>,
    pub preferred_name: Option<String>,
    pub note: String,
    /// A promise about his role is open.
    pub promised: bool,
}

/// A look at the tactic before a match.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct TacticReview {
    pub strengths: Vec<String>,
    pub weaknesses: Vec<String>,
    /// Roles and instructions that get in each other's way.
    pub conflicts: Vec<String>,
    /// Players out of position or in roles that do not suit them.
    pub warnings: Vec<String>,
    /// Space left open without the ball: cells of a 6 by 4 grid in the
    /// team's frame (own goal at the left), true where nobody is near.
    pub open_space: Vec<bool>,
    pub open_notes: Vec<String>,
    pub complexity: f32,
    pub capacity: f32,
    pub matchups: Vec<Matchup>,
    pub disagreements: Vec<Disagreement>,
}

/// The tactic's strengths, weaknesses, conflicts and match-ups.
pub fn review(world: &World, career: &Career) -> TacticReview {
    let club = career.club_id;
    let (tactic, eleven) = expected_eleven(world, career, club);
    let slots = tactic.slots();
    let oop = tactic.oop_slots();
    let plans = tactic.slot_plans();
    let behaviours: Vec<Behaviour> = slots.iter().enumerate().map(|(k, s)| Behaviour::for_shape(s.position, oop[k].position, &plans[k])).collect();
    let i = &tactic.instructions;
    let mut strengths = Vec::new();
    let mut weaknesses = Vec::new();
    let mut conflicts = Vec::new();
    let mut warnings = Vec::new();

    // Who plays where: the sheet keeps slot order for the players it has.
    let player_at = |k: usize| -> Option<&Player> { eleven.iter().find(|(s, _)| *s == slots[k]).map(|(_, p)| *p) };

    // ----- conflicts between roles and instructions
    let playmakers: Vec<usize> = (1..slots.len()).filter(|&k| behaviours[k].target >= 1.3).collect();
    for (a, &ka) in playmakers.iter().enumerate() {
        for &kb in &playmakers[a + 1..] {
            if (slots[ka].x - slots[kb].x).abs() < 0.08 && (slots[ka].y - slots[kb].y).abs() < 0.3 {
                conflicts.push(format!("Two playmakers ({} and {}) want the ball in the same space.", plans[ka].role.info().name, plans[kb].role.info().name));
            }
        }
    }
    for (side, name) in [(0.0f32, "left"), (1.0f32, "right")] {
        let wide = (1..slots.len()).any(|k| {
            let y = slots[k].y;
            let on_side = if side < 0.5 { y < 0.3 } else { y > 0.7 };
            on_side && behaviours[k].width > -0.1 && slots[k].x > 0.3
        });
        if !wide {
            conflicts.push(format!("Nobody gives width on the {name} in possession."));
        }
    }
    let attacking_backs =
        (1..slots.len()).filter(|&k| matches!(slots[k].position, LB | RB) && (behaviours[k].advance >= 0.08 || behaviours[k].runs >= 0.6)).count();
    let holder = (1..slots.len()).any(|k| matches!(slots[k].position, DM | CM) && behaviours[k].runs < 0.3 && behaviours[k].advance <= 0.0);
    if attacking_backs == 2 && !holder && i.advanced.rest_defence == 0 {
        conflicts.push("Both full-backs go forward and no midfielder holds to cover them.".into());
    }
    let runners = (1..slots.len()).filter(|&k| behaviours[k].runs >= 0.6 || behaviours[k].advance >= 0.06).count();
    if runners >= 7 && i.advanced.rest_defence < 3 {
        conflicts.push(format!("{runners} players push forward: very few stay behind the ball."));
    }
    let false_nine = (1..slots.len()).any(|k| plans[k].role == Role::FalseNine);
    let beyond = (1..slots.len()).any(|k| matches!(slots[k].position, LW | RW | AM) && behaviours[k].runs >= 1.0);
    if false_nine && !beyond {
        conflicts.push("The false nine drops off but nobody runs beyond him.".into());
    }
    let target_man = (1..slots.len()).any(|k| behaviours[k].hold_up && slots[k].position == ST);
    if target_man && i.cross_style == crate::tactics::CrossStyle::Low {
        conflicts.push("Low crosses do not suit the target forward.".into());
    }
    if i.advanced.drop_midfielder && !(1..slots.len()).any(|k| matches!(slots[k].position, DM | CM)) {
        conflicts.push("No central midfielder to drop between the centre-backs.".into());
    }
    if i.on_loss == crate::tactics::OnLoss::Regroup && i.advanced.counter_press_secs > 0 {
        conflicts.push("Counter-press time is set but the team regroups when it loses the ball.".into());
    }
    if i.advanced.cutbacks && i.patience == crate::tactics::Patience::EarlyCrosses {
        conflicts.push("Cutbacks need the byline; early crosses never get there.".into());
    }
    if i.patience == crate::tactics::Patience::WorkIntoBox && i.shots == crate::tactics::Amount::More {
        conflicts.push("Work ball into box conflicts with shoot on sight.".into());
    }
    if i.build_up == crate::tactics::BuildUp::PlayThrough && i.advanced.own_box == crate::tactics::OwnBox::Clear {
        conflicts.push("Playing through the press conflicts with clearing the ball in your own box.".into());
    }
    if i.time_wasting && i.gk_speed == crate::tactics::GkSpeed::Quickly {
        conflicts.push("Wasting time conflicts with distributing quickly from the goalkeeper.".into());
    }
    if i.engagement < 42 && i.prevent_short_gk {
        conflicts.push("Preventing short goalkeeper distribution requires pressing higher than a low block.".into());
    }
    if i.line_height < 20 && i.line_behaviour == crate::tactics::LineBehaviour::StepUp {
        conflicts.push("Stepping up for offside conflicts with holding a much deeper defensive line.".into());
    }

    // ----- strengths and weaknesses of this squad in this tactic
    let defenders: Vec<&Player> = (0..slots.len()).filter(|&k| slots[k].position == CB).filter_map(player_at).collect();
    let squad_eleven: Vec<&Player> = eleven.iter().map(|(_, p)| *p).collect();
    let cb_pace = avg(&defenders, |p| p.attributes.pace);
    if i.line_height >= 65 && cb_pace < 62.0 {
        weaknesses.push(format!("A high line with slow centre-backs (pace about {cb_pace:.0})."));
    } else if i.line_height >= 65 {
        strengths.push("Quick enough at the back to hold a high line.".into());
    }
    let stamina = avg(&squad_eleven, |p| p.attributes.stamina);
    if i.pressing >= 65 && stamina < 62.0 {
        weaknesses.push(format!("Heavy pressing with a squad short of stamina (about {stamina:.0}); they will tire."));
    } else if i.pressing >= 65 {
        strengths.push("The legs to press for ninety minutes.".into());
    }
    let technique = avg(&squad_eleven, |p| ((u16::from(p.attributes.passing) + u16::from(p.attributes.first_touch)) / 2) as u8);
    if i.directness <= 35 && technique < 60.0 {
        weaknesses.push("Short passing asks a lot of players who are not comfortable on the ball.".into());
    } else if i.directness <= 35 && technique >= 68.0 {
        strengths.push("Good enough on the ball to keep it.".into());
    }
    let aerial = avg(&squad_eleven, |p| p.attributes.heading);
    if matches!(i.cross_style, crate::tactics::CrossStyle::Floated) && aerial < 58.0 {
        weaknesses.push("Floated crosses for forwards who are not strong in the air.".into());
    }
    let pace_up =
        avg(&(1..slots.len()).filter(|&k| matches!(slots[k].position, ST | LW | RW)).filter_map(player_at).collect::<Vec<_>>(), |p| p.attributes.pace);
    if i.on_win == crate::tactics::OnWin::Counter && pace_up >= 72.0 {
        strengths.push("Pace up front to make the counter-attack count.".into());
    }
    if strengths.is_empty() {
        strengths.push("A sound fit for the squad, without standout strengths.".into());
    }

    // ----- players out of position or ill-suited to roles
    for k in 0..slots.len() {
        let Some(p) = player_at(k) else { continue };
        let pos = slots[k].position;
        if pos != p.position && !p.other_positions.contains(&pos) {
            let f = p.familiarity_in(pos);
            warnings.push(format!("{} is not used to playing {:?} ({}% familiar).", p.person.full_name(), pos, f));
        }
        let role = plans[k].role;
        let standard = default_role(pos);
        if role != standard && i16::from(role_rating(p, role)) + 8 < i16::from(role_rating(p, standard)) {
            warnings.push(format!("{} does not suit the {} role.", p.person.full_name(), role.info().name));
        }
    }

    // ----- open space without the ball
    let (cols, rows) = (6usize, 4usize);
    let mut open_space = vec![false; cols * rows];
    let mut open_notes = Vec::new();
    for c in 0..cols {
        for r in 0..rows {
            let (cx, cy) = ((c as f32 + 0.5) / cols as f32 * 0.7, (r as f32 + 0.5) / rows as f32);
            let near =
                oop.iter().skip(1).map(|s| (((s.x * 0.9 + 0.01 - cx) * 105.0).powi(2) + ((s.y - cy) * 68.0 * 0.72).powi(2)).sqrt()).fold(f32::MAX, f32::min);
            let open = near > 13.0;
            open_space[r * cols + c] = open;
            if open && (1..=3).contains(&c) {
                let third = ["deep in your half", "in front of the defence", "in midfield", "in midfield"][c];
                let lane = ["down the left", "in the left half-space", "in the right half-space", "down the right"][r];
                open_notes.push(format!("Space {lane} {third}."));
            }
        }
    }

    // ----- match-ups against the next opponent (filtered through staff analysis)
    let mut matchups = Vec::new();
    let (advisor, quality) = tactical_advisor(world, club);
    let advisor_id = advisor.map(|s| u64::from(s.id)).unwrap_or(0);
    if let Some(f) = career.next_fixture() {
        let opp = if f.home == club { f.away } else { f.home };
        let (_, theirs) = expected_eleven(world, career, opp);
        for k in 1..slots.len() {
            let Some(p) = player_at(k) else { continue };
            let s = slots[k];
            // Their slot nearest ours, in our frame.
            let Some((ts, tp)) = theirs
                .iter()
                .filter(|(t, _)| t.position != GK)
                .min_by(|a, b| {
                    let da = (1.0 - a.0.x - s.x).powi(2) + (1.0 - a.0.y - s.y).powi(2);
                    let db = (1.0 - b.0.x - s.x).powi(2) + (1.0 - b.0.y - s.y).powi(2);
                    da.total_cmp(&db)
                })
                .copied()
            else {
                continue;
            };
            let a = &p.attributes;
            let b = &tp.attributes;
            let noise = staff_blur(career.seed ^ u64::from(opp) ^ (advisor_id << 16), 300 + k as u64, quality, 10.0).round() as i32;
            let (edge, note) = if matches!(s.position, CB | LB | RB | DM) {
                let pace = i32::from(a.pace) - i32::from(b.pace) + noise;
                let duel = (i32::from(a.tackling) + i32::from(a.marking)) / 2 - (i32::from(b.dribbling) + i32::from(b.off_ball)) / 2 + noise;
                let air = i32::from(a.heading) - i32::from(b.heading);
                let edge = (pace + duel + air / 2) / 2;
                let note = if pace <= -12 {
                    format!("{} is much quicker than {}.", tp.person.full_name(), p.person.full_name())
                } else if air <= -12 && tp.appearance.height_cm >= 186 {
                    format!("{} will win headers against {}.", tp.person.full_name(), p.person.full_name())
                } else if edge >= 8 {
                    format!("{} should handle {}.", p.person.full_name(), tp.person.full_name())
                } else {
                    "An even contest.".to_string()
                };
                (edge, note)
            } else {
                let pace = i32::from(a.pace) - i32::from(b.pace) + noise;
                let duel = (i32::from(a.dribbling) + i32::from(a.off_ball)) / 2 - (i32::from(b.tackling) + i32::from(b.marking)) / 2 + noise;
                let edge = (pace + duel) / 2;
                let note = if pace >= 12 {
                    format!("{} has the legs on {}: get the ball to him.", p.person.full_name(), tp.person.full_name())
                } else if edge >= 8 {
                    format!("{} should get the better of {}.", p.person.full_name(), tp.person.full_name())
                } else if edge <= -8 {
                    format!("{} will find {} hard to beat.", p.person.full_name(), tp.person.full_name())
                } else {
                    "An even contest.".to_string()
                };
                (edge, note)
            };
            matchups.push(Matchup {
                ours: p.person.full_name(),
                our_position: s.position,
                theirs: tp.person.full_name(),
                their_position: ts.position,
                edge,
                note,
            });
        }
        matchups.sort_by_key(|m| std::cmp::Reverse(m.edge.abs()));
        let max_matchups = if quality < 40 { 2 } else if quality < 60 { 4 } else { 6 };
        matchups.truncate(max_matchups);
    }

    let (complexity, capacity, _) = super::training::tactical_learning(world, career);
    if complexity > capacity {
        warnings.push(format!(
            "The tactic asks a lot ({complexity:.0} things to remember against about {capacity:.0} the squad and staff can take in): it will take longer to learn."
        ));
    }
    TacticReview {
        strengths,
        weaknesses,
        conflicts,
        warnings,
        open_space,
        open_notes,
        complexity,
        capacity,
        matchups,
        disagreements: disagreements(world, career),
    }
}

// ------------------------------------------------------------ recommendations

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Fit {
    pub name: String,
    /// Average suitability of the best eleven, 1 to 100.
    pub score: f32,
    pub note: String,
}

fn assistant_advisor(world: &World, club: Id) -> (Option<&crate::model::Staff>, u8) {
    if let Some(am) = world.club_staff(club).find(|s| s.role == StaffRole::AssistantManager) {
        let q = ((u16::from(am.attributes.tactical) * 2 + u16::from(am.attributes.judging_ability)) / 3).clamp(15, 99) as u8;
        return (Some(am), q);
    }
    tactical_advisor(world, club)
}

/// How well each formation suits the squad, filtered through the assistant
/// manager's tactical eye: elite assistants judge objectively, while weaker
/// ones carry perception noise and lean toward their own preferred shape.
pub fn formation_fits(world: &World, career: &Career) -> Vec<Fit> {
    let club = career.club_id;
    let squad: Vec<&Player> = world.squad(club).filter(|p| p.squad == SquadRole::Senior).collect();
    let squad = if squad.len() >= 11 { squad } else { world.squad(club).collect() };
    let (advisor, quality) = assistant_advisor(world, club);
    let advisor_id = advisor.map(|s| u64::from(s.id)).unwrap_or(0);
    let pref = advisor.map(|s| s.preferred_formation.as_str()).unwrap_or("");
    let bias_boost = if quality < 75 { f32::from(75 - quality) * 0.1 } else { 0.0 };
    let mut out: Vec<Fit> = FORMATIONS
        .iter()
        .enumerate()
        .map(|(idx, f)| {
            let slots = crate::tactics::formation_slots(f);
            let sel = auto_select_slots(&slots, &squad, |id| squad.iter().find(|p| p.id == id).is_some_and(|p| sheets::available_for_senior(career, p)), |_| 1.0);
            let ratings: Vec<f32> = sel.starters.iter().zip(&slots).filter_map(|(id, s)| world.player((*id)?).map(|p| slot_rating(p, s.position))).collect();
            let raw = if ratings.is_empty() { 0.0 } else { ratings.iter().sum::<f32>() / ratings.len() as f32 };
            let noise = staff_blur(career.seed ^ (advisor_id << 16), 100 + idx as u64, quality, 5.0);
            let pref_bonus = if !pref.is_empty() && *f == pref { bias_boost } else { 0.0 };
            let score = (raw + noise + pref_bonus).clamp(1.0, 99.0);
            let weakest = sel
                .starters
                .iter()
                .zip(&slots)
                .filter_map(|(id, s)| world.player((*id)?).map(|p| (slot_rating(p, s.position), s.position)))
                .min_by(|a, b| a.0.total_cmp(&b.0));
            let mut note = weakest.map(|(r, pos)| format!("Weakest spot: {pos:?} ({r:.0}).")).unwrap_or_default();
            if pref_bonus >= 2.0 {
                if let Some(s) = advisor {
                    note.push_str(&format!(" ({} favours this shape.)", s.person.last_name));
                }
            }
            Fit { name: f.to_string(), score: (score * 10.0).round() / 10.0, note }
        })
        .collect();
    out.sort_by(|a, b| b.score.total_cmp(&a.score));
    out
}

/// How well each playing style's roles suit the squad, filtered through the
/// assistant manager's tactical eye and preferred playing style.
pub fn style_fits(world: &World, career: &Career) -> Vec<Fit> {
    let club = career.club_id;
    let squad: Vec<&Player> = world.squad(club).collect();
    let (advisor, quality) = assistant_advisor(world, club);
    let advisor_id = advisor.map(|s| u64::from(s.id)).unwrap_or(0);
    let pref_styles = advisor.map(|s| styles::styles_for(s.preferred_style)).unwrap_or(&[]);
    let bias_boost = if quality < 75 { f32::from(75 - quality) * 0.1 } else { 0.0 };
    let mut out: Vec<Fit> = styles::styles()
        .iter()
        .enumerate()
        .map(|(idx, s)| {
            let slots = s.tactic.slots();
            let sel = auto_select_slots(&slots, &squad, |id| squad.iter().find(|p| p.id == id).is_some_and(|p| sheets::available_for_senior(career, p)), |_| 1.0);
            let plans = &s.tactic.plans;
            let ratings: Vec<f32> =
                sel.starters.iter().enumerate().filter_map(|(k, id)| world.player((*id)?).map(|p| f32::from(role_rating(p, plans[k].role)))).collect();
            let raw = if ratings.is_empty() { 0.0 } else { ratings.iter().sum::<f32>() / ratings.len() as f32 };
            let noise = staff_blur(career.seed ^ (advisor_id << 16), 200 + idx as u64, quality, 5.0);
            let pref_bonus = if pref_styles.contains(&s.name) { bias_boost } else { 0.0 };
            let score = (raw + noise + pref_bonus).clamp(1.0, 99.0);
            Fit { name: s.name.to_string(), score: (score * 10.0).round() / 10.0, note: s.description.to_string() }
        })
        .collect();
    out.sort_by(|a, b| b.score.total_cmp(&a.score));
    out
}

// ------------------------------------------------------------ testing

/// What a few test matches against the next opponent showed.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct TestReport {
    pub opponent: String,
    pub runs: u32,
    pub wins: u32,
    pub draws: u32,
    pub losses: u32,
    pub goals_for: f32,
    pub goals_against: f32,
    pub xg_for: f32,
    pub xg_against: f32,
    pub shots_for: f32,
    pub shots_against: f32,
    pub possession: f32,
    pub field_tilt: f32,
    pub notes: Vec<String>,
}

/// Plays the current tactic against the next opponent a few times in the
/// full engine (behind closed doors: nothing is saved).
pub fn test_tactic(world: &World, career: &Career, runs: u32) -> Result<TestReport, String> {
    let club = career.club_id;
    let f = career.next_fixture().ok_or("no match coming up")?;
    let opp = if f.home == club { f.away } else { f.home };
    let home = f.home == club;
    let ours = sheets::build_sheet(world, career, club, !home);
    let mut theirs = sheets::build_sheet(world, career, opp, home);
    sheets::adapt_to_opponent(world, &mut theirs, &ours);
    let (h, a) = if home { (ours, theirs) } else { (theirs, ours) };
    let side = usize::from(!home);
    let runs = runs.clamp(1, 12);
    let mut r = TestReport {
        opponent: world.club(opp).map(|c| c.short_name.clone()).unwrap_or_default(),
        runs,
        wins: 0,
        draws: 0,
        losses: 0,
        goals_for: 0.0,
        goals_against: 0.0,
        xg_for: 0.0,
        xg_against: 0.0,
        shots_for: 0.0,
        shots_against: 0.0,
        possession: 0.0,
        field_tilt: 0.0,
        notes: Vec::new(),
    };
    let mut crosses = 0.0;
    let mut turnovers = 0.0;
    for k in 0..runs {
        let cond = MatchConditions {
            pitch_length: 105.0,
            pitch_width: 68.0,
            weather: Weather::Clear,
            home_advantage: true,
            referee_strictness: 50,
            referee: Default::default(),
            pitch: crate::matchsim::NEUTRAL_PITCH,
            temperature: 14,
            knockout: false,
            seed: career.seed ^ (u64::from(f.id) << 8) ^ u64::from(k) ^ 0x7e57,
            aggregate: [0, 0],
        };
        let o = engine::simulate_with(&h, &a, &cond, false);
        let (gf, ga) = if side == 0 { (o.home_goals, o.away_goals) } else { (o.away_goals, o.home_goals) };
        match gf.cmp(&ga) {
            std::cmp::Ordering::Greater => r.wins += 1,
            std::cmp::Ordering::Equal => r.draws += 1,
            std::cmp::Ordering::Less => r.losses += 1,
        }
        r.goals_for += f32::from(gf);
        r.goals_against += f32::from(ga);
        r.xg_for += o.stats[side].xg;
        r.xg_against += o.stats[1 - side].xg;
        r.shots_for += f32::from(o.stats[side].shots);
        r.shots_against += f32::from(o.stats[1 - side].shots);
        r.possession += o.stats[side].possession;
        if let Some(an) = o.analysis.as_deref() {
            r.field_tilt += if side == 0 { an.field_tilt } else { 100.0 - an.field_tilt };
            crosses += f32::from(an.teams[side].crosses);
            turnovers += f32::from(an.teams[side].high_turnovers);
        }
    }
    let n = runs as f32;
    for v in
        [&mut r.goals_for, &mut r.goals_against, &mut r.xg_for, &mut r.xg_against, &mut r.shots_for, &mut r.shots_against, &mut r.possession, &mut r.field_tilt]
    {
        *v = (*v / n * 10.0).round() / 10.0;
    }
    r.notes.push(format!("About {:.0} crosses and {:.0} balls won high up the pitch a match.", crosses / n, turnovers / n));
    if r.xg_against > r.xg_for * 1.4 {
        r.notes.push("They created clearly more: consider a safer approach.".into());
    } else if r.xg_for > r.xg_against * 1.4 {
        r.notes.push("The tactic carved out more chances than it gave away.".into());
    }
    if r.possession < 40.0 {
        r.notes.push("Expect to have little of the ball.".into());
    }
    Ok(r)
}

// ------------------------------------------------------------ set pieces

/// The set-piece coach's suggestion: takers, routines and marking jobs
/// for the current line-up, with a short explanation.
pub fn set_piece_advice(world: &World, career: &Career) -> (SetPieces, SetPieceTakers, Vec<String>) {
    let club = career.club_id;
    let (tactic, eleven) = expected_eleven(world, career, club);
    let slots = tactic.slots();
    let k_of = |id: Id| slots.iter().position(|s| eleven.iter().any(|(es, p)| es == s && p.id == id)).map(|k| k as u8);
    let mut notes = Vec::new();
    let coach = world
        .club_staff(club)
        .filter(|s| matches!(s.role, StaffRole::SetPieceCoach | StaffRole::Coach | StaffRole::AssistantManager | StaffRole::Manager))
        .max_by_key(|s| {
            let bonus: u16 = if s.role == StaffRole::SetPieceCoach { 10 } else { 0 };
            (u16::from(s.attributes.set_pieces) + bonus, s.attributes.set_pieces)
        });
    let quality = coach.map(|c| c.attributes.set_pieces).unwrap_or(35);
    if let Some(c) = coach {
        notes.push(format!("From {} ({}, set pieces {}).", c.person.full_name(), c.role.title(), c.attributes.set_pieces));
    } else {
        notes.push("No set-piece or coaching specialist on staff: using basic defaults.".into());
    }
    let (mut sp, takers, more) = recommend(&eleven.iter().map(|(s, p)| (*s, *p)).collect::<Vec<_>>(), &slots, &k_of);
    if quality < 45 {
        // A weak set-piece coach only covers basic takers and leaves custom
        // routines / specialist long-throw traps unplanned.
        sp.routines.truncate(1);
        notes.push("Basic set-piece setup only — a coach stronger on dead balls would build full routines.".into());
    } else if quality < 60 {
        sp.routines.truncate(3);
        notes.extend(more.into_iter().take(2));
    } else {
        notes.extend(more);
    }
    // A good coach also works out who picks up their best headers.
    if quality >= 60 {
        if let Some(f) = career.next_fixture() {
            let opp = if f.home == club { f.away } else { f.home };
            let (_, theirs) = expected_eleven(world, career, opp);
            let mut headers: Vec<&Player> = theirs.iter().map(|(_, p)| *p).collect();
            headers
                .sort_by_key(|p| std::cmp::Reverse(u16::from(p.attributes.heading) + u16::from(p.attributes.jumping) + u16::from(p.appearance.height_cm) / 2));
            let mut markers: Vec<(Slot, &Player)> = eleven.iter().filter(|(s, _)| s.position != GK).copied().collect();
            markers.sort_by_key(|(_, p)| {
                std::cmp::Reverse(u16::from(p.attributes.heading) + u16::from(p.attributes.marking) + u16::from(p.appearance.height_cm) / 2)
            });
            let count = if quality >= 75 { 3 } else { 2 };
            for (h, (_, m)) in headers.iter().take(count).zip(markers.iter()) {
                if let Some(k) = k_of(m.id) {
                    sp.assignments.push(MarkJob { slot: k, player: h.id });
                    notes.push(format!("{} picks up {} at set pieces.", m.person.full_name(), h.person.full_name()));
                }
            }
        }
    } else {
        notes.push("A specialist set-piece coach would also plan who marks whom.".into());
    }
    (sp, takers, notes)
}

/// Routines and takers that suit an eleven: the best headers attack the
/// ball, the best deliverers take them, long throws when someone can.
pub(crate) fn recommend(eleven: &[(Slot, &Player)], slots: &[Slot], k_of: &dyn Fn(Id) -> Option<u8>) -> (SetPieces, SetPieceTakers, Vec<String>) {
    let _ = slots;
    let mut notes = Vec::new();
    let outfield: Vec<&Player> = eleven.iter().filter(|(s, _)| s.position != GK).map(|(_, p)| *p).collect();
    let best = |f: &dyn Fn(&Player) -> i32| outfield.iter().copied().max_by_key(|p| f(p));
    let aerial = |p: &Player| i32::from(p.attributes.heading) + i32::from(p.attributes.jumping) + i32::from(p.appearance.height_cm) / 2;
    let mut by_air: Vec<&Player> = outfield.clone();
    by_air.sort_by_key(|p| std::cmp::Reverse(aerial(p)));
    let mut takers = SetPieceTakers::default();
    let left = best(&|p| i32::from(p.attributes.corners) + if p.foot == Foot::Right { 3 } else { 0 });
    let right = best(&|p| i32::from(p.attributes.corners) + if p.foot == Foot::Left { 3 } else { 0 });
    takers.corners_left = left.map(|p| p.id);
    takers.corners_right = right.map(|p| p.id);
    takers.free_kicks = best(&|p| i32::from(p.attributes.free_kick_taking)).map(|p| p.id);
    takers.free_kicks_indirect = best(&|p| i32::from(p.attributes.crossing)).map(|p| p.id);
    let mut pens: Vec<&Player> = outfield.clone();
    pens.sort_by_key(|p| std::cmp::Reverse(i32::from(p.attributes.penalty_taking) * 2 + i32::from(p.attributes.composure)));
    takers.penalty_order = pens.iter().take(5).map(|p| p.id).collect();
    let thrower = best(&|p| i32::from(p.attributes.long_throws)).filter(|p| p.attributes.long_throws >= 70);
    takers.long_throws = thrower.map(|p| p.id);
    if let Some(p) = left {
        notes.push(format!("{} takes corners from the left.", p.person.full_name()));
    }

    let strong_air = by_air.iter().take(3).map(|p| aerial(p)).sum::<i32>() / 3 >= 230;
    let delivery = if strong_air { Delivery::FarPost } else { Delivery::NearPost };
    let mut corner = setpieces::template(RoutineKind::Corner, delivery);
    corner.name = if strong_air { "Big men at the far post".into() } else { "Near-post flick".into() };
    // Put the best headers on the target and post jobs, a quick one short.
    let mut jobs: Vec<Job> = Vec::new();
    let tasks = [(Task::Target, 0.93, 0.58), (Task::FarPost, 0.92, 0.66), (Task::NearPost, 0.94, 0.44)];
    for ((task, x, y), p) in tasks.iter().zip(by_air.iter()) {
        if let Some(k) = k_of(p.id) {
            jobs.push(Job { slot: k, task: *task, x: *x, y: *y });
        }
    }
    let rest: Vec<&Player> = by_air.iter().skip(3).copied().collect();
    if let Some(p) = rest.iter().max_by_key(|p| p.attributes.off_ball) {
        if let Some(k) = k_of(p.id) {
            jobs.push(Job { slot: k, task: Task::Decoy, x: 0.94, y: 0.52 });
        }
    }
    let mut stay: Vec<&Player> = rest.iter().copied().filter(|p| !jobs.iter().any(|j| Some(j.slot) == k_of(p.id))).collect();
    stay.sort_by_key(|p| std::cmp::Reverse(p.attributes.pace));
    for (p, y) in stay.iter().take(2).zip([0.35, 0.65]) {
        if let Some(k) = k_of(p.id) {
            jobs.push(Job { slot: k, task: Task::StayBack, x: 0.5, y });
        }
    }
    if let Some(p) = stay.get(2) {
        if let Some(k) = k_of(p.id) {
            jobs.push(Job { slot: k, task: Task::EdgeOfBox, x: 0.82, y: 0.5 });
        }
    }
    corner.jobs = jobs.clone();
    let mut free_kick = setpieces::template(RoutineKind::FreeKick, delivery);
    free_kick.name = "Wide free kick to the box".into();
    free_kick.jobs = jobs;
    let mut sp = SetPieces { routines: vec![corner, free_kick], ..SetPieces::default() };
    sp.corner_left = Some(0);
    sp.corner_right = Some(0);
    sp.free_kick_left = Some(1);
    sp.free_kick_right = Some(1);
    notes.push(if strong_air {
        "Plenty of height: aim corners at the far post for the big men.".to_string()
    } else {
        "Not much height: near-post deliveries and quick movement.".to_string()
    });
    if let Some(t) = thrower {
        let mut throw = setpieces::template(RoutineKind::ThrowIn, Delivery::NearPost);
        throw.throw = ThrowStyle::Long;
        throw.name = "Long throw".into();
        throw.jobs.retain(|j| k_of_slot_valid(j.slot));
        if let Some(p) = by_air.first().and_then(|p| k_of(p.id)) {
            throw.jobs = vec![Job { slot: p, task: Task::Target, x: 0.94, y: 0.5 }];
        }
        sp.routines.push(throw);
        sp.throw_left = Some(2);
        sp.throw_right = Some(2);
        notes.push(format!("{} has a long throw: use it in the final third.", t.person.full_name()));
    }
    (sp, takers, notes)
}

fn k_of_slot_valid(slot: u8) -> bool {
    slot < 11
}

// ------------------------------------------------------------ import and export

/// A tactic as text, to share or keep outside the game. Line-ups, named
/// opposition instructions and set-piece marking jobs stay behind: they
/// belong to one squad.
pub fn export_tactic(career: &Career, name: &str) -> Result<String, String> {
    export_tactic_for(career, None, name)
}

pub fn export_tactic_for(career: &Career, team: Option<&str>, name: &str) -> Result<String, String> {
    let cs = career.clubs.get(&career.club_id).ok_or("no club")?;
    let src = match team {
        Some("reserve") => career.extra.develop.u21_tactic.as_ref().unwrap_or(&cs.tactic),
        Some("youth") => career.extra.develop.u18_tactic.as_ref().unwrap_or(&cs.tactic),
        _ => &cs.tactic,
    };
    let t = shareable(src);
    let doc = serde_json::json!({ "fsw_tactic": 1, "name": name, "tactic": t });
    serde_json::to_string_pretty(&doc).map_err(|e| e.to_string())
}

/// A tactic as it is shared: the plan without this club's players (line-up,
/// bench, takers, player-specific orders and substitutions).
pub fn shareable(tactic: &Tactic) -> Tactic {
    let mut t = tactic.clone();
    t.lineup.clear();
    t.bench.clear();
    t.auto_select = true;
    t.opposition.retain(|o| o.player.is_none());
    t.set_pieces.assignments.clear();
    t.takers = SetPieceTakers::default();
    t.match_plan.subs.clear();
    t
}

/// Reads a tactic exported with [`export_tactic`]; the club's line-up and
/// takers are kept.
pub fn import_tactic(career: &mut Career, text: &str) -> Result<String, String> {
    import_tactic_for(career, None, text)
}

pub fn import_tactic_for(career: &mut Career, team: Option<&str>, text: &str) -> Result<String, String> {
    let v: serde_json::Value = serde_json::from_str(text.trim()).map_err(|_| "that is not a tactic file".to_string())?;
    if v.get("fsw_tactic").and_then(|x| x.as_u64()).is_none() {
        return Err("that is not a tactic file".into());
    }
    let name = v.get("name").and_then(|x| x.as_str()).unwrap_or("Imported tactic").to_string();
    let t: Tactic =
        serde_json::from_value(v.get("tactic").cloned().ok_or("the file has no tactic")?).map_err(|e| format!("the tactic could not be read: {e}"))?;
    match team {
        Some("reserve") | Some("youth") => {
            let mut next = t.validated()?;
            next.lineup.clear();
            next.bench.clear();
            next.auto_select = true;
            next.opposition.retain(|o| o.player.is_none());
            super::set_tactic_for(career, team, next)?;
            Ok(name)
        }
        _ => {
            let club = career.club_id;
            let cs = career.clubs.get_mut(&club).ok_or("no club")?;
            let keep = cs.tactic.clone();
            let mut t = Tactic { lineup: keep.lineup, bench: keep.bench, auto_select: keep.auto_select, takers: keep.takers, ..t }.validated()?;
            t.opposition.retain(|o| o.player.is_none());
            cs.tactic = t;
            Ok(name)
        }
    }
}

// ------------------------------------------------------------ the players

/// The role a squad player plays in the tactic, if he is in the line-up.
fn role_in_tactic(career: &Career, id: Id) -> Option<(Role, Position)> {
    let cs = career.clubs.get(&career.club_id)?;
    let k = cs.tactic.lineup.iter().position(|s| *s == Some(id))?;
    let plans = cs.tactic.slot_plans();
    let slots = cs.tactic.slots();
    Some((plans.get(k)?.role, slots.get(k)?.position))
}

/// Players who dislike the role they are asked to play: not one they
/// prefer, and one they are worse at than the standard role.
pub fn disagreements(world: &World, career: &Career) -> Vec<Disagreement> {
    let mut out = Vec::new();
    for p in world.squad(career.club_id).filter(|p| p.squad == SquadRole::Senior) {
        let Some((role, pos)) = role_in_tactic(career, p.id) else { continue };
        if let Some(d) = disagreement(p, role, pos) {
            let promised = open_role_promise(career, p.id).is_some();
            out.push(Disagreement { promised, ..d });
        }
    }
    out
}

fn disagreement(p: &Player, role: Role, pos: Position) -> Option<Disagreement> {
    let prefs = &p.record.preferred_roles;
    if prefs.contains(&role) {
        return None;
    }
    let hates = crate::tactics::roles::dislikes(p).contains(&role);
    if prefs.is_empty() && !hates {
        return None;
    }
    let standard = default_role(pos);
    let poor = i16::from(role_rating(p, role)) + 5 < i16::from(role_rating(p, standard));
    let strong_willed = p.hidden.personality.independence >= 60 || p.hidden.personality.ambition >= 70;
    if !poor && !strong_willed && !hates {
        return None;
    }
    let preferred = prefs.iter().copied().find(|r| r.fits(pos)).or_else(|| prefs.first().copied());
    let note = match preferred {
        _ if hates => format!("{} hates playing as a {}.", p.person.full_name(), role.info().name),
        Some(r) => format!("{} would rather play as a {} than a {}.", p.person.full_name(), r.info().name, role.info().name),
        None => format!("{} is not happy playing as a {}.", p.person.full_name(), role.info().name),
    };
    Some(Disagreement {
        player: p.id,
        name: p.person.full_name(),
        role,
        role_name: role.info().name.to_string(),
        preferred,
        preferred_name: preferred.map(|r| r.info().name.to_string()),
        note,
        promised: false,
    })
}

/// A factor for the squad-dynamics view: how a player feels about his role.
pub(crate) fn role_factor(career: &Career, p: &Player) -> Option<(i32, String)> {
    let (role, pos) = role_in_tactic(career, p.id)?;
    if p.record.preferred_roles.first() == Some(&role) {
        return Some((3, format!("He plays as a {}, his favourite role.", role.info().name)));
    }
    let d = disagreement(p, role, pos)?;
    if open_role_promise(career, p.id).is_some() {
        return Some((-1, format!("{} You promised him a change.", d.note)));
    }
    let v = -(3 + i32::from(p.hidden.personality.independence) / 25);
    Some((v, d.note))
}

const PROMISE_PREFIX: &str = "Play as ";

fn open_role_promise(career: &Career, player: Id) -> Option<&crate::talk::comms::Commitment> {
    career
        .talk
        .comms
        .commitments
        .iter()
        .find(|c| c.who == crate::talk::Who::Player(player) && c.status == crate::talk::comms::CommitStatus::Open && c.text.starts_with(PROMISE_PREFIX))
}

/// Promises a player a role within four weeks.
pub fn promise_role(world: &World, career: &mut Career, player: Id, role: Role) -> Result<String, String> {
    let p = world.player(player).filter(|p| p.club_id == Some(career.club_id)).ok_or("not one of your players")?;
    if open_role_promise(career, player).is_some() {
        return Err("you have already promised him a role".into());
    }
    let text = format!("{PROMISE_PREFIX}{} within four weeks.", role.info().name);
    let due = career.date.add_days(28);
    crate::talk::comms::commit(world, career, crate::talk::Who::Player(player), crate::talk::comms::CommitKind::Promise, text, Some(due), None);
    career.talk.shift_mood(player, 3);
    Ok(format!("{} is pleased and will hold you to it.", p.person.full_name()))
}

/// Settles a role promise when it comes due: kept if he is in the line-up
/// in that role.
pub(crate) fn role_promise_kept(career: &Career, player: Id, text: &str) -> bool {
    let wanted = text.trim_start_matches(PROMISE_PREFIX).trim_end_matches(" within four weeks.");
    role_in_tactic(career, player).is_some_and(|(r, _)| r.info().name == wanted)
}

pub(crate) fn is_role_promise(text: &str) -> bool {
    text.starts_with(PROMISE_PREFIX)
}

/// Once a week: after a poor run, a senior player may come with an idea
/// about the tactics, drawn from the recent matches.
pub(crate) fn weekly(world: &World, career: &mut Career) {
    if !career.seat.manager || career.sacked || career.tactics_lab.club_id != Some(career.club_id) {
        return;
    }
    let today = career.date;
    if career.tactics_lab.last_suggestion.is_some_and(|d| d.days_until(today) < 28) {
        return;
    }
    let recent: Vec<&MatchSummary> = career.tactics_lab.matches.iter().rev().take(4).collect();
    if recent.len() < 4 {
        return;
    }
    let points: u32 = recent
        .iter()
        .map(|m| {
            if m.goals_for > m.goals_against {
                3
            } else if m.goals_for == m.goals_against {
                1
            } else {
                0
            }
        })
        .sum();
    if points > 4 {
        return;
    }
    let xg_for: f32 = recent.iter().map(|m| m.xg_for).sum::<f32>() / 4.0;
    let xg_against: f32 = recent.iter().map(|m| m.xg_against).sum::<f32>() / 4.0;
    let shots_for: f32 = recent.iter().map(|m| f32::from(m.shots_for)).sum::<f32>() / 4.0;
    let possession: f32 = recent.iter().map(|m| m.possession).sum::<f32>() / 4.0;
    // The most senior voice in the squad with something to say.
    let speaker = world
        .squad(career.club_id)
        .filter(|p| p.squad == SquadRole::Senior && p.attributes.leadership >= 60)
        .max_by_key(|p| (p.attributes.leadership, p.ability));
    let Some(sp) = speaker else { return };
    let mut idea = if xg_against > 1.8 {
        "We are too open at the back. Could we sit a bit deeper, or keep an extra man behind the ball?"
    } else if shots_for < 9.0 {
        "We are not getting shots away. Could we get more men into the box, or play quicker?"
    } else if possession < 40.0 {
        "We keep giving the ball away. Could we play it shorter and be more patient?"
    } else if xg_for > xg_against {
        "We are creating more than they are but not winning. I think it will turn; I would keep going."
    } else {
        "Teams have worked us out. Could we change the shape for a game or two?"
    }
    .to_string();
    if let Some(d) = disagreement(sp, role_in_tactic(career, sp.id).map(|r| r.0).unwrap_or(default_role(sp.position)), sp.position) {
        if let Some(r) = d.preferred_name {
            idea = format!("{idea} And honestly, I would be more use to you as a {r}.");
        }
    }
    let name = sp.person.full_name();
    let sp_id = sp.id;
    let body = format!(
        "{name} asked for a word after training. \"{idea}\"\n\nOne win in the last four league and cup games has the senior players talking. Look at the Analysis tab to compare recent matches."
    );
    career.message(&name, "A player's view on the tactics", body);
    let reason = format!("{name} wants a word about the tactics: \"{idea}\"");
    crate::talk::initiative::ask(
        world,
        career,
        crate::talk::initiative::Ask::new(
            crate::talk::Who::Player(sp_id),
            crate::talk::comms::Subject::Tactics,
            &reason,
            format!("tactics-senior-{sp_id}-{}", today.to_days()),
        ),
    );
    career.tactics_lab.last_suggestion = Some(today);
}

// ------------------------------------------------------------ views

/// The last match's analysis with names, for the analysis screens.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct AnalysisView {
    pub home: String,
    pub away: String,
    pub score: [u8; 2],
    pub analysis: MatchAnalysis,
    /// Player names and shirt numbers by id.
    pub names: Vec<(Id, String, u8)>,
    /// The side of the career's club (0 home, 1 away), if it played.
    pub side: Option<u8>,
}

pub fn analysis_view(home: &TeamSheet, away: &TeamSheet, score: [u8; 2], analysis: &MatchAnalysis, club: Id) -> AnalysisView {
    let names = home.starters.iter().chain(&home.bench).chain(&away.starters).chain(&away.bench).map(|p| (p.id, p.name.clone(), p.number)).collect();
    let side = if home.club_id == club {
        Some(0)
    } else if away.club_id == club {
        Some(1)
    } else {
        None
    };
    AnalysisView { home: home.short_name.clone(), away: away.short_name.clone(), score, analysis: analysis.clone(), names, side }
}

/// Everything for the tactics lab screens.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct LabView {
    pub matches: Vec<MatchSummary>,
    pub routines: Vec<RoutineStat>,
    pub delegate_opposition: bool,
    pub report: Option<OppositionReport>,
    pub review: TacticReview,
    pub formations: Vec<Fit>,
    pub styles: Vec<Fit>,
    pub last: Option<AnalysisView>,
    pub plan_templates: Vec<crate::tactics::PlanRule>,
}

pub fn view(world: &World, career: &Career) -> LabView {
    let club = career.club_id;
    let lab = if career.tactics_lab.club_id == Some(club) { career.tactics_lab.clone() } else { TacticsLab::default() };
    let report = career.next_fixture().and_then(|f| opposition_report(world, career, if f.home == club { f.away } else { f.home }));
    let last = career.last_match.as_ref().and_then(|m| {
        let a = m.outcome.analysis.as_deref()?;
        Some(analysis_view(&m.home, &m.away, [m.outcome.home_goals, m.outcome.away_goals], a, club))
    });
    LabView {
        matches: lab.matches,
        routines: lab.routines,
        delegate_opposition: lab.delegate_opposition,
        report,
        review: review(world, career),
        formations: formation_fits(world, career),
        styles: style_fits(world, career),
        last,
        plan_templates: crate::tactics::MatchPlan::templates(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::career::{advance, new_career, play_match, Seat, Stop};
    use crate::Pack;

    fn setup() -> (World, Career, Pack) {
        let pack = Pack::england();
        let mut world = crate::generate(&pack, 7);
        let club = world.competitions.iter().find(|c| c.tier == Some(1)).unwrap().club_ids[0];
        let career = new_career(&mut world, club, Seat::club(false, true)).unwrap();
        (world, career, pack)
    }

    #[test]
    fn reports_reviews_and_recommendations() {
        let (world, career, _) = setup();
        let f = career.next_fixture().unwrap();
        let opp = if f.home == career.club_id { f.away } else { f.home };
        let r = opposition_report(&world, &career, opp).unwrap();
        assert!(!r.approach.is_empty() && !r.dangerous.is_empty());
        assert!(!r.suggested.is_empty(), "the assistant suggests something");
        let rv = review(&world, &career);
        assert_eq!(rv.open_space.len(), 24);
        assert!(!rv.matchups.is_empty());
        assert!(rv.capacity > 0.0);
        let fits = formation_fits(&world, &career);
        assert_eq!(fits.len(), crate::tactics::FORMATIONS.len());
        assert!(fits[0].score >= fits[fits.len() - 1].score);
        assert!(!style_fits(&world, &career).is_empty());
        let (sp, takers, notes) = set_piece_advice(&world, &career);
        assert!(sp.routines.len() >= 2 && takers.corners_left.is_some() && !notes.is_empty());
        let v = view(&world, &career);
        assert!(v.report.is_some() && !v.plan_templates.is_empty());
    }

    #[test]
    fn test_matches_are_repeatable_and_change_nothing() {
        let (world, career, _) = setup();
        let before = serde_json::to_string(&career).unwrap();
        let a = test_tactic(&world, &career, 2).unwrap();
        let b = test_tactic(&world, &career, 2).unwrap();
        assert_eq!(a, b);
        assert_eq!(a.wins + a.draws + a.losses, 2);
        assert_eq!(before, serde_json::to_string(&career).unwrap());
    }

    #[test]
    fn export_and_import_round_trip() {
        let (_, mut career, _) = setup();
        let club = career.club_id;
        let t = &mut career.clubs.get_mut(&club).unwrap().tactic;
        t.instructions.advanced.half_spaces = true;
        t.instructions.mentality = 71;
        let text = export_tactic(&career, "Mine").unwrap();
        career.clubs.get_mut(&club).unwrap().tactic.instructions.mentality = 30;
        assert_eq!(import_tactic(&mut career, &text).unwrap(), "Mine");
        let t = &career.clubs[&club].tactic;
        assert_eq!(t.instructions.mentality, 71);
        assert!(t.instructions.advanced.half_spaces);
        assert!(import_tactic(&mut career, "nonsense").is_err());
    }

    #[test]
    fn matches_are_logged_and_delegation_sets_instructions() {
        let (mut world, mut career, pack) = setup();
        career.tactics_lab.delegate_opposition = true;
        career.tactics_lab.club_id = Some(career.club_id);
        let mut played = 0;
        while played < 2 {
            match advance(&mut world, &mut career, &pack) {
                Stop::MatchDay { .. } => {
                    let m = play_match(&mut world, &mut career, &pack, false).unwrap();
                    let ours = if m.home.club_id == career.club_id { &m.home } else { &m.away };
                    assert!(ours.opposition.iter().any(|o| o.player.is_some()), "the assistant marked someone");
                    played += 1;
                }
                Stop::Sacked | Stop::SeasonEnd { .. } => break,
                Stop::Week { .. } => {}
                Stop::IntlMatchDay { .. } => {}
            }
        }
        assert_eq!(career.tactics_lab.matches.len(), 2);
        assert!(career.tactics_lab.matches.iter().all(|m| m.field_tilt.is_some()));
        assert!(view(&world, &career).last.is_some());
    }

    #[test]
    fn role_promises_and_disagreements() {
        let (mut world, mut career, _) = setup();
        let club = career.club_id;
        let tactic = career.clubs[&club].tactic.clone();
        // Line up the first outfielder in a role he does not want.
        let slots = tactic.slots();
        let k = slots.iter().position(|s| s.position == Position::ST).unwrap();
        let id = world.squad(club).find(|p| p.position == Position::ST && p.squad == SquadRole::Senior).unwrap().id;
        let cs = career.clubs.get_mut(&club).unwrap();
        cs.tactic.lineup = vec![None; slots.len()];
        cs.tactic.lineup[k] = Some(id);
        let mut plans = cs.tactic.slot_plans();
        plans[k].role = Role::TargetForward;
        cs.tactic.plans = plans;
        let p = world.players.iter_mut().find(|p| p.id == id).unwrap();
        p.record.preferred_roles = vec![Role::Poacher];
        p.hidden.personality.independence = 80;
        let p = world.player(id).unwrap();
        let (v, _) = role_factor(&career, p).unwrap();
        assert!(v < 0);
        assert!(disagreements(&world, &career).iter().any(|d| d.player == id));
        promise_role(&world, &mut career, id, Role::Poacher).unwrap();
        assert!(promise_role(&world, &mut career, id, Role::Poacher).is_err());
        let c = career.talk.comms.commitments.last().unwrap().text.clone();
        assert!(is_role_promise(&c));
        assert!(!role_promise_kept(&career, id, &c));
        let cs = career.clubs.get_mut(&club).unwrap();
        let mut plans = cs.tactic.slot_plans();
        plans[k].role = Role::Poacher;
        cs.tactic.plans = plans;
        assert!(role_promise_kept(&career, id, &c));
        assert!(role_factor(&career, world.player(id).unwrap()).unwrap().0 > 0);
    }
}
