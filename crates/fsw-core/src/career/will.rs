//! Will they do as they are told? Players' personalities meet the tactic: a
//! self-confident forward ignores "shoot less", a nervous defender will not
//! hold a high line, a hot head keeps flying into tackles. A player who
//! trusts the manager enough follows the instruction anyway.
//!
//! On match day the refused instruction is simply dropped for that player
//! (or, for the nervous defender, he sits deeper than the others), so the
//! engine plays what he actually does.

use serde::Serialize;

use super::Career;
use crate::model::{Id, Player, Position, World};
use crate::tactics::{Instructions, SetPieceTakers, SlotPlan};
use crate::talk::Who;

crate::knobs! {
    KNOBS in "tactics.will", group "tactics", section "Players who ignore instructions";
    /// Trust in the manager (-100 to 100) at which a player follows an instruction he does not like.
    pub TRUST_TO_OBEY: i8 = 50 => [0, 100];
    /// A defensive line at or above this (0 to 100) worries nervous defenders.
    pub HIGH_LINE: u8 = 70 => [50, 100];
}

/// What a player would rather not do.
#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Refuse {
    ShootLess,
    SaferPasses,
    HoldPosition,
    HighLine,
    PressMore,
    TackleLess,
    StayBack,
    PlayOutOfPosition,
    SetPieceEgo,
    SubReluctance,
}

impl Refuse {
    pub fn instruction(self) -> &'static str {
        match self {
            Refuse::ShootLess => "Shoot less often",
            Refuse::SaferPasses => "Safer passes",
            Refuse::HoldPosition => "Hold position",
            Refuse::HighLine => "A high defensive line",
            Refuse::PressMore => "Press more",
            Refuse::TackleLess => "Ease off tackles",
            Refuse::StayBack => "Stay back",
            Refuse::PlayOutOfPosition => "Play out of position",
            Refuse::SetPieceEgo => "Defer set pieces",
            Refuse::SubReluctance => "Accept early substitution",
        }
    }

    fn apply(self, plan: &mut SlotPlan) {
        let pi = &mut plan.instructions;
        match self {
            Refuse::ShootLess => pi.shooting = 0,
            Refuse::SaferPasses => pi.passing = 0,
            Refuse::HoldPosition => pi.hold_position = false,
            Refuse::HighLine => pi.drop_deeper = true,
            Refuse::PressMore => pi.pressing = 0,
            Refuse::TackleLess => pi.tackling = 0,
            Refuse::StayBack => pi.stay_back = false,
            Refuse::PlayOutOfPosition => {
                pi.hold_position = false;
                pi.roam = true;
            }
            Refuse::SetPieceEgo => {
                pi.shooting = pi.shooting.max(1);
            }
            Refuse::SubReluctance => {}
        }
    }
}

/// One player's objection to an instruction.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Objection {
    pub slot: u8,
    pub player: Id,
    pub name: String,
    pub refuse: Refuse,
    pub instruction: &'static str,
    /// Why, in a sentence.
    pub why: String,
    /// His trust in you now, and whether that is enough to follow it anyway.
    pub trust: i8,
    pub follows: bool,
}

/// Everything a player would rather not do in his slot.
fn objections_of(p: &Player, position: Position, plan: &SlotPlan, ins: &Instructions, takers: &SetPieceTakers) -> Vec<(Refuse, String)> {
    let c = &p.hidden.personality;
    let a = &p.attributes;
    let pi = &plan.instructions;
    let first = p.person.first_name.clone();
    let mut v = Vec::new();
    // Unknown personalities (older data) never object.
    if c.self_confidence == 0 && c.cooperativeness == 0 && c.temperament == 0 {
        return v;
    }
    let attacker = matches!(position, Position::ST | Position::AM | Position::LW | Position::RW);
    let nat_attacker = matches!(p.position, Position::ST | Position::AM | Position::LW | Position::RW);
    let defender = matches!(position, Position::CB | Position::LB | Position::RB | Position::DM);
    if pi.shooting < 0 && attacker && c.self_confidence >= 75 && c.cooperativeness < 50 {
        v.push((Refuse::ShootLess, format!("{first} rates himself too highly not to shoot.")));
    }
    if pi.passing < 0 && a.flair >= 75 && c.independence >= 60 {
        v.push((Refuse::SaferPasses, format!("{first} has the flair to try the hard pass and will.")));
    }
    if pi.hold_position && a.flair >= 75 && c.independence >= 55 {
        v.push((Refuse::HoldPosition, format!("{first} likes to wander and finds standing still boring.")));
    }
    if ins.line_height >= HIGH_LINE() && matches!(position, Position::CB | Position::LB | Position::RB) && (c.pressure < 35 || c.self_confidence < 35) {
        v.push((Refuse::HighLine, format!("{first} gets nervous with space behind him and drops deeper than the others.")));
    }
    if pi.pressing > 0 && (a.work_rate < 40 || c.professionalism < 30) {
        v.push((Refuse::PressMore, format!("{first} will not do the extra running.")));
    }
    if pi.tackling < 0 && c.temperament < 30 {
        v.push((Refuse::TackleLess, format!("{first} is hot-headed and still flies into tackles.")));
    }
    if pi.stay_back && c.ambition >= 80 && a.flair >= 65 {
        v.push((Refuse::StayBack, format!("{first} wants to get forward and join the attacks.")));
    }
    if nat_attacker && defender && c.self_confidence >= 65 && c.cooperativeness < 55 {
        v.push((
            Refuse::PlayOutOfPosition,
            format!("{first} hates being asked to defend out of position and tends to drift forward."),
        ));
    }
    if attacker && c.self_confidence >= 84 && c.cooperativeness < 42 {
        let pen_first = takers.penalty_list().first().copied();
        let fk_left = takers.free_kick_taker(false);
        let fk_right = takers.free_kick_taker(true);
        let already_main_taker = pen_first == Some(p.id) && (fk_left == Some(p.id) || fk_right == Some(p.id));
        if !already_main_taker {
            v.push((
                Refuse::SetPieceEgo,
                format!("{first} expects to be the main man on penalties and dead balls."),
            ));
        }
    }
    if c.temperament < 32 && c.self_confidence >= 75 && c.professionalism < 45 {
        v.push((
            Refuse::SubReluctance,
            format!("{first} reacts badly if hauled off early and may clash on the touchline."),
        ));
    }
    v
}

/// Trust a player has in his current manager (-100 to 100). For the user's
/// squad this is the real relationship; for AI-managed squads in active
/// leagues it is derived from his morale, recent playing time, professionalism
/// and the manager's reputation.
fn manager_trust(world: &World, career: &Career, p: &Player) -> i8 {
    if p.club_id == Some(career.club_id) && career.manages(career.club_id) {
        return crate::talk::relations::get(world, career, Who::Player(p.id), Who::User).trust;
    }
    let mood = i32::from(career.talk.mood(p.id));
    let mgr_rep = p
        .club_id
        .and_then(|c| world.club_staff(c).find(|s| s.role == crate::model::StaffRole::Manager))
        .map(|m| i32::from(m.reputation))
        .unwrap_or(50);
    let apps = career.players.get(&p.id).map(|s| i32::from(s.apps)).unwrap_or(0);
    let played_bonus = (apps.min(10) * 2) - 6;
    let prof = (i32::from(p.hidden.personality.professionalism) - 50) / 3;
    let raw = 25 + mood / 2 + (mgr_rep - 50) / 2 + played_bonus + prof;
    raw.clamp(-100, 100) as i8
}

/// Captain leadership & big-match stakes discipline modifier for a lineup.
fn lineup_discipline_bonus(world: &World, career: &Career, club_id: Id, takers: &SetPieceTakers, lineup: &[Option<Id>]) -> i16 {
    let on_pitch = |id: Id| lineup.iter().flatten().any(|&x| x == id);
    let (cap, vice, third) = super::extra::captaincy::leaders_of(world, career, club_id);
    let pitch_captain = [takers.captain, cap, vice, third].into_iter().flatten().find(|&id| on_pitch(id));
    let leader = pitch_captain
        .and_then(|id| world.player(id))
        .map(|p| i16::from(p.attributes.leadership))
        .unwrap_or_else(|| {
            lineup
                .iter()
                .flatten()
                .filter_map(|id| world.player(*id))
                .map(|p| i16::from(p.attributes.leadership))
                .max()
                .unwrap_or(50)
        });
    let captain_bonus = ((leader - 60) / 3).clamp(0, 12);
    // Big cup / continental / derby match today raises discipline by +8.
    let big_match = career
        .season
        .fixtures
        .iter()
        .find(|f| f.date == career.date && (f.home == club_id || f.away == club_id))
        .is_some_and(|f| {
            let opp = if f.home == club_id { f.away } else { f.home };
            let is_derby = world.club(club_id).is_some_and(|c| c.rival_ids.contains(&opp));
            f.kind == crate::career::FixtureKind::Cup
                || is_derby
                || world.competition(f.competition_id).is_some_and(|c| c.is_continental())
        });
    captain_bonus + if big_match { 8 } else { 0 }
}

/// The objections of a club's line-up to its tactic. `lineup` holds the
/// player in each slot.
#[allow(clippy::too_many_arguments)]
pub fn objections(
    world: &World,
    career: &Career,
    club_id: Id,
    slots: &[crate::tactics::Slot],
    plans: &[SlotPlan],
    ins: &Instructions,
    takers: &SetPieceTakers,
    lineup: &[Option<Id>],
) -> Vec<Objection> {
    let mut out = Vec::new();
    let bonus = lineup_discipline_bonus(world, career, club_id, takers, lineup);
    for (k, id) in lineup.iter().enumerate() {
        let (Some(id), Some(slot), Some(plan)) = (id, slots.get(k), plans.get(k)) else { continue };
        let Some(p) = world.player(*id) else { continue };
        let found = objections_of(p, slot.position, plan, ins, takers);
        if found.is_empty() {
            continue;
        }
        let trust = manager_trust(world, career, p);
        let eff_trust = i16::from(trust) + bonus;
        for (refuse, why) in found {
            out.push(Objection {
                slot: k as u8,
                player: p.id,
                name: p.person.full_name(),
                refuse,
                instruction: refuse.instruction(),
                why,
                trust,
                follows: eff_trust >= i16::from(TRUST_TO_OBEY()),
            });
        }
    }
    out
}

/// Drops the instructions the club's players will not follow from a team
/// sheet's plans (slot order), and returns the active refusals so the sheet
/// can also wire match-day behavioural effects (`SubReluctance`, `SetPieceEgo`).
#[allow(clippy::too_many_arguments)]
pub fn apply(
    world: &World,
    career: &Career,
    club_id: Id,
    slots: &[crate::tactics::Slot],
    plans: &mut [SlotPlan],
    ins: &Instructions,
    takers: &SetPieceTakers,
    lineup: &[Option<Id>],
) -> Vec<Objection> {
    let mut refused = Vec::new();
    for o in objections(world, career, club_id, slots, plans, ins, takers, lineup) {
        if !o.follows {
            if let Some(plan) = plans.get_mut(usize::from(o.slot)) {
                o.refuse.apply(plan);
            }
            refused.push(o);
        }
    }
    refused
}
