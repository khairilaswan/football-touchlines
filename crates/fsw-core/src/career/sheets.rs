//! Turning a club's squad and tactic into a team sheet for a match.

use super::kit_design;
use crate::matchsim::{MatchPlayer, SheetKit, TeamSheet};
use crate::model::{DefensiveApproach, Mentality, Pressing};
use crate::model::{crest_seed32, Id, Player, Position, World};
use crate::tactics::roles::{default_role, role_rating};
use crate::tactics::{
    ai_plan, auto_select_slots, styles, Amount, DefendZone, Instructions, MarkingScheme, OppInstruction, PressZone, ShowFoot, SlotPlan, Tactic,
};

use super::Career;

/// The playing style an AI manager uses: one of the styles that suit their
/// broad preference, the same one every match.
pub fn ai_style(m: &crate::model::Staff) -> &'static str {
    ai_style_in(m, 0)
}

/// The style for a season: curious, adaptable managers try another of
/// their styles in alternate seasons; the rest keep theirs.
fn ai_style_in(m: &crate::model::Staff, year: i32) -> &'static str {
    let names = styles::styles_for(m.preferred_style);
    let c = &m.personality;
    let experiments = year > 0 && c.curiosity >= 60 && c.adaptability >= 50;
    let turn = if experiments { year.rem_euclid(2) as usize } else { 0 };
    names[(m.id as usize + turn) % names.len()]
}

/// How much risk an AI manager takes and how readily they change things
/// during a match, 0 to 1, from personality (0.5 when not known).
pub fn ai_temperament(m: &crate::model::Staff) -> (f32, f32) {
    let c = &m.personality;
    let n = |v: u8| if v == 0 { 0.5 } else { f32::from(v) / 100.0 };
    let mut risk = (n(c.ambition) + n(c.competitiveness) + n(c.self_confidence) + (1.0 - n(c.patience))) / 4.0;
    if m.profile.filled {
        risk += match m.profile.mentality {
            Mentality::VeryDefensive => -0.15,
            Mentality::Defensive => -0.08,
            Mentality::Balanced => 0.0,
            Mentality::Positive => 0.06,
            Mentality::Attacking => 0.12,
        };
    }
    let flex = (n(c.adaptability) + n(c.curiosity) + n(m.attributes.tactical)) / 3.0;
    (risk.clamp(0.0, 1.0), flex.clamp(0.0, 1.0))
}

/// The detailed instructions a manager adds to a style: a manager with
/// little tactical knowledge leaves them alone, a knowledgeable one sets
/// several, all following their own habits.
fn ai_detail(t: &mut Tactic, m: &crate::model::Staff) {
    let know = m.attributes.tactical;
    if know < 50 {
        return;
    }
    let deep = know >= 70;
    let a = &mut t.instructions.advanced;
    let ins_pressing = t.instructions.pressing;
    match m.preferred_style {
        crate::model::PlayingStyle::Possession => {
            a.half_spaces = true;
            a.keeper_in_build_up = deep;
            a.drop_midfielder = deep && t.formation.starts_with('4');
            a.third_man_runs = deep;
        }
        crate::model::PlayingStyle::Direct => {
            a.box_presence = Amount::More;
            a.switch_play = if deep { Amount::More } else { Amount::Standard };
            a.play_for_set_pieces = deep;
        }
        crate::model::PlayingStyle::Counter => {
            a.compactness = 1;
            a.rest_defence = if deep { 4 } else { 0 };
            a.late_runs = deep;
        }
        crate::model::PlayingStyle::Pressing => {
            a.trigger_back_pass = true;
            a.trigger_poor_touch = deep;
            a.counter_press_secs = if deep { 6 } else { 0 };
        }
        crate::model::PlayingStyle::Balanced => {
            a.cutbacks = deep;
            a.switch_play = Amount::More;
        }
    }
    if m.profile.filled {
        match m.profile.defending {
            DefensiveApproach::DeepBlock => {
                a.defend_zone = DefendZone::Box;
                a.vertical_compactness = 1;
            }
            DefensiveApproach::HighLine if deep => a.vertical_compactness = 1,
            _ => {}
        }
        if m.profile.pressing == Pressing::High && ins_pressing >= 60 {
            a.trigger_touchline = true;
            a.press_zone = if deep { PressZone::Wide } else { PressZone::Everywhere };
        }
    }
    if deep && m.attributes.defending >= 70 {
        a.marking = MarkingScheme::Zonal;
    }
}

/// The tactic an AI manager uses: their preferred formation, a playing
/// style that suits them, nudged by their own mentality, pressing and
/// defensive habits. It uses the same tactical framework as the player's.
pub fn ai_tactic(world: &World, club_id: Id) -> Tactic {
    ai_tactic_in(world, club_id, 0)
}

/// [`ai_tactic`] for a given season (0 for no season): managers who like to
/// experiment change style over the years, and every manager brings a
/// match plan and the detailed instructions their knowledge allows.
pub fn ai_tactic_in(world: &World, club_id: Id, year: i32) -> Tactic {
    let manager = world.club_staff(club_id).find(|s| s.role == crate::model::StaffRole::Manager);
    let Some(m) = manager else { return Tactic::new("4-4-2", Instructions::balanced()) };
    ai_tactic_for(m, year)
}

/// The tactic one AI coach sets up, wherever he works (a club or a
/// national team).
pub fn ai_tactic_for(m: &crate::model::Staff, year: i32) -> Tactic {
    let Some(style) = styles::by_name(ai_style_in(m, year)) else { return Tactic::new(&m.preferred_formation, Instructions::for_style(m.preferred_style)) };
    let mut t = Tactic::new(&m.preferred_formation, style.tactic.instructions.clone());
    if style.tactic.formation == t.formation {
        t.oop_formation = style.tactic.oop_formation.clone();
    }
    if m.profile.filled {
        let nudge = |v: u8, d: i16| (i16::from(v) + d).clamp(5, 95) as u8;
        let ins = &mut t.instructions;
        ins.mentality = nudge(
            ins.mentality,
            match m.profile.mentality {
                Mentality::VeryDefensive => -12,
                Mentality::Defensive => -6,
                Mentality::Balanced => 0,
                Mentality::Positive => 5,
                Mentality::Attacking => 10,
            },
        );
        ins.pressing = nudge(
            ins.pressing,
            match m.profile.pressing {
                Pressing::Low => -10,
                Pressing::Mid => 0,
                Pressing::High => 10,
            },
        );
        ins.line_height = nudge(
            ins.line_height,
            match m.profile.defending {
                DefensiveApproach::DeepBlock => -10,
                DefensiveApproach::Standard => 0,
                DefensiveApproach::HighLine => 10,
            },
        );
    }
    t.plans = style.plans_for(&t.slots(), &t.oop_slots());
    t.style = Some(style.name.to_string());
    ai_detail(&mut t, m);
    let (risk, flex) = ai_temperament(m);
    t.match_plan = ai_plan(risk, flex);
    t
}

/// The tactic a club plays with: the player's own when they manage it, else
/// what its AI manager picks.
pub fn club_tactic(world: &World, career: &Career, club_id: Id) -> Tactic {
    match career.clubs.get(&club_id) {
        Some(c) if career.manages(club_id) => c.tactic.clone(),
        _ => ai_tactic_in(world, club_id, career.season.year),
    }
}

/// An AI manager's changes for one opponent, before kick-off: how much they
/// change depends on their tactical knowledge. They drop the line against
/// quick forwards, go more direct against a press their defenders cannot
/// play through, sit deeper against a much stronger side, and ask for their
/// most dangerous attacker to be marked tightly.
pub fn adapt_to_opponent(world: &World, sheet: &mut TeamSheet, opp: &TeamSheet) {
    let manager = world.club_staff(sheet.club_id).find(|s| s.role == crate::model::StaffRole::Manager);
    let Some(m) = manager else { return };
    let know = m.attributes.tactical;
    if know < 40 {
        return;
    }
    let k = f32::from(know - 40) / 60.0;
    let mean = |ps: &[&MatchPlayer], f: &dyn Fn(&MatchPlayer) -> u8| -> f32 {
        if ps.is_empty() {
            return 60.0;
        }
        ps.iter().map(|p| f32::from(f(p))).sum::<f32>() / ps.len() as f32
    };
    let theirs: Vec<(Position, &MatchPlayer)> = opp.slots.iter().map(|s| s.position).zip(opp.starters.iter()).collect();
    let ours: Vec<(Position, &MatchPlayer)> = sheet.slots.iter().map(|s| s.position).zip(sheet.starters.iter()).collect();
    fn pick<'a>(list: &[(Position, &'a MatchPlayer)], pos: &[Position]) -> Vec<&'a MatchPlayer> {
        list.iter().filter(|(p, _)| pos.contains(p)).map(|(_, p)| *p).collect()
    }
    let their_front = pick(&theirs, &[Position::ST, Position::LW, Position::RW]);
    let our_back = pick(&ours, &[Position::GK, Position::CB]);
    let step = |v: u8, d: f32| (f32::from(v) + d * k).round().clamp(5.0, 95.0) as u8;
    let quicker = mean(&their_front, &|p| p.attributes.pace) - mean(&pick(&ours, &[Position::CB]), &|p| p.attributes.pace) > 8.0;
    let calm = mean(&our_back, &|p| ((u16::from(p.attributes.passing) + u16::from(p.attributes.composure)) / 2) as u8);
    let strength = |s: &TeamSheet| {
        s.starters.iter().map(|p| f32::from(crate::worldgen::players::ability_for(p.natural_position, &p.attributes))).sum::<f32>()
            / s.starters.len().max(1) as f32
    };
    let gap = strength(opp) - strength(sheet);
    let danger = their_front
        .iter()
        .max_by_key(|p| (crate::worldgen::players::ability_for(p.natural_position, &p.attributes), p.id))
        .map(|p| (p.id, p.left_foot, p.right_foot));
    let ins = &mut sheet.instructions;
    if quicker {
        ins.line_height = step(ins.line_height, -12.0);
    }
    if opp.instructions.pressing >= 65 && calm < 60.0 {
        ins.directness = step(ins.directness, 15.0);
    }
    if gap > 6.0 {
        ins.mentality = step(ins.mentality, -10.0);
        ins.engagement = step(ins.engagement, -10.0);
    } else if gap < -6.0 {
        ins.mentality = step(ins.mentality, 8.0);
    }
    if know >= 60 && sheet.opposition.iter().all(|o| o.player.is_none()) {
        if let Some((id, left, right)) = danger {
            let weaker = match (left, right) {
                (l, r) if l > 0 && r > 0 && l.abs_diff(r) >= 20 => ShowFoot::Weaker,
                _ => ShowFoot::Default,
            };
            sheet.opposition.push(OppInstruction { player: Some(id), tight: true, show: weaker, ..Default::default() });
        }
    }
}

/// An AI manager drops a style role a player does badly for the standard
/// role of the position.
pub(crate) fn ai_roles(plans: &mut [SlotPlan], slots: &[crate::tactics::Slot], players: &[Option<&Player>]) {
    for (k, plan) in plans.iter_mut().enumerate() {
        let (Some(p), Some(slot)) = (players.get(k).copied().flatten(), slots.get(k)) else { continue };
        let standard = default_role(slot.position);
        if plan.role != standard && i16::from(role_rating(p, plan.role)) + 8 < i16::from(role_rating(p, standard)) {
            plan.role = standard;
        }
    }
}

pub(crate) fn match_player(p: &Player, condition: f32, number: u8) -> MatchPlayer {
    MatchPlayer {
        id: p.id,
        name: p.person.full_name(),
        number: p.contract.as_ref().and_then(|c| c.squad_number).unwrap_or(number),
        natural_position: p.position,
        ability: p.ability,
        attributes: p.attributes.clone(),
        condition,
        injury_proneness: p.hidden.injury_proneness,
        height_cm: p.appearance.height_cm,
        left_foot: p.left_foot,
        right_foot: p.right_foot,
        discipline: discipline(p),
        traits: p.traits.clone(),
        pds: Default::default(),
        sub_reluctant: false,
        imprints: Vec::new(),
    }
}

/// How faithfully a player sticks to instructions, from personality: the
/// professional, cooperative and level-headed follow them; impulsive,
/// independent players with flair improvise. 0 when not known.
pub fn discipline(p: &Player) -> u8 {
    let c = &p.hidden.personality;
    let parts = [c.professionalism, c.cooperativeness, c.temperament, 100u8.saturating_sub(c.impulsiveness), 100u8.saturating_sub(c.independence)];
    if parts.iter().take(3).any(|&v| v == 0) {
        return 0;
    }
    let flair = u16::from(p.attributes.flair.min(100));
    let sum: u16 = parts.iter().map(|&v| u16::from(v)).sum::<u16>() + (100 - flair);
    (sum / 6).clamp(1, 100) as u8
}

/// Whether a player can be picked today.
pub fn available(career: &Career, id: Id) -> bool {
    career.players.get(&id).map(|s| s.injury_days == 0 && s.suspended == 0 && s.global_ban == 0).unwrap_or(true)
        && !crate::talk::comms::on_leave(career, id)
        && super::extra::registration::eligible(career, id)
        && !career.intl.is_away(id, career.date)
}

/// Whether a player can be picked for a senior matchday sheet today: checks
/// fitness, bans, leave, international duty, and senior squad registration
/// (so over-21 Reserve/Youth players cannot bypass registration limits).
pub fn available_for_senior(career: &Career, p: &Player) -> bool {
    available(career, p.id) && super::extra::registration::senior_match_eligible(career, p)
}

/// Whether a player can be picked for a senior competitive fixture in `comp`:
/// checks fitness, competition-scoped bans (so domestic bans do not block
/// continental fixtures and vice versa), leave, international duty, and senior
/// registration.
pub fn available_for_senior_in_comp(world: &World, career: &Career, p: &Player, comp: Id) -> bool {
    let continental = super::is_continental_comp(world, comp);
    career
        .players
        .get(&p.id)
        .map(|s| s.injury_days == 0 && !s.banned_in_scope(Some(comp), continental))
        .unwrap_or(true)
        && !crate::talk::comms::on_leave(career, p.id)
        && super::extra::registration::eligible(career, p.id)
        && super::extra::registration::senior_match_eligible(career, p)
        && !career.intl.is_away(p.id, career.date)
}

/// Whether a player can play for a youth/reserve side today (senior squad
/// registration omissions do not bar overage players from U21 fixtures).
pub fn available_for_youth(career: &Career, id: Id) -> bool {
    career.players.get(&id).map(|s| s.injury_days == 0 && s.suspended == 0 && s.global_ban == 0).unwrap_or(true)
        && !crate::talk::comms::on_leave(career, id)
        && !career.intl.is_away(id, career.date)
}

pub fn condition(career: &Career, id: Id) -> f32 {
    career.players.get(&id).map(|s| s.condition).unwrap_or(1.0)
}

/// Whether a player on loan may not face this opponent: his loan bars him
/// from playing his parent club in this competition, with no fee to lift
/// the ban that the club will pay. The career club pays the fee whenever it
/// picks him; an AI club only for a player in its best eleven, and only if
/// it has the money.
pub fn barred_vs_parent(world: &World, career: &Career, club_id: Id, p: &Player, opponent: Id, league: bool) -> bool {
    let Some(l) = &p.loan else { return false };
    if l.parent_id != opponent || !l.clauses.vs_parent.bars(league) {
        return false;
    }
    let Some(fee) = l.clauses.vs_parent_fee else { return true };
    if career.manages(club_id) {
        return false;
    }
    let better = world.squad(club_id).filter(|q| q.squad == crate::model::SquadRole::Senior && q.ability > p.ability).count();
    better >= 11 || world.club(club_id).is_none_or(|c| c.finances.balance < fee)
}

/// The team sheet a club fields today. A user-managed club with a fixed
/// line-up keeps it where every chosen player is available.
pub fn build_sheet(world: &World, career: &Career, club_id: Id, away: bool) -> TeamSheet {
    build_sheet_vs(world, career, club_id, away, None)
}

/// As [`build_sheet`], for a competitive fixture against `vs` (the opponent,
/// whether it is a league match and the competition): loanees barred from
/// facing their parent club and players banned in that competition sit it
/// out.
pub fn build_sheet_vs(world: &World, career: &Career, club_id: Id, away: bool, vs: Option<(Id, bool, Id)>) -> TeamSheet {
    let club = world.club(club_id).expect("club exists");
    let tactic = club_tactic(world, career, club_id);
    let formation = tactic.formation.clone();
    let slots = tactic.slots();
    let oop = tactic.oop_slots();
    let squad: Vec<&Player> = world.squad(club_id).collect();
    let user_fixed = career.manages(club_id) && !tactic.auto_select;
    let barred: Vec<Id> = match vs {
        Some((opp, league, _)) => squad.iter().filter(|p| barred_vs_parent(world, career, club_id, p, opp, league)).map(|p| p.id).collect(),
        None => Vec::new(),
    };
    let comp = vs.map(|(_, _, c)| c);
    let available = |id: Id| {
        squad
            .iter()
            .find(|p| p.id == id)
            .is_some_and(|p| match comp {
                Some(c) => available_for_senior_in_comp(world, career, p, c),
                None => available_for_senior(career, p),
            })
            && !barred.contains(&id)
    };

    let bench_limit = bench_size_for(world, vs.map(|(_, _, c)| c));
    let readiness = |id: Id| {
        let cond = condition(career, id);
        let excess = super::training::jaded_excess_of(super::training::player_jaded(career, id));
        (cond - excess * 0.25).clamp(0.1, 1.0)
    };
    let auto = crate::tactics::auto_select_slots_with_bench(&slots, &squad, &available, readiness, bench_limit);
    let mut starters: Vec<Option<Id>> = auto.starters.clone();
    let mut bench: Vec<Id> = auto.bench.clone();
    if user_fixed && tactic.lineup.len() == slots.len() {
        let ok = |id: &Id| squad.iter().any(|p| p.id == *id) && available(*id);
        // Keep each chosen player who can play; fill gaps from the auto pick.
        let mut chosen: Vec<Option<Id>> = tactic.lineup.iter().map(|s| s.filter(ok)).collect();
        let mut used: Vec<Id> = chosen.iter().flatten().copied().collect();
        for (i, slot) in chosen.iter_mut().enumerate() {
            if slot.is_none() {
                let pick = auto
                    .starters
                    .iter()
                    .flatten()
                    .chain(auto.bench.iter())
                    .find(|id| !used.contains(id))
                    .copied()
                    .or_else(|| starters.get(i).copied().flatten());
                if let Some(p) = pick {
                    used.push(p);
                    *slot = Some(p);
                }
            }
        }
        starters = chosen;
        let mut b: Vec<Id> = tactic.bench.iter().copied().filter(|id| ok(id) && !used.contains(id)).take(bench_limit).collect();
        for id in auto.starters.iter().flatten().chain(auto.bench.iter()) {
            if b.len() >= bench_limit {
                break;
            }
            if !used.contains(id) && !b.contains(id) {
                b.push(*id);
            }
        }
        bench = b;
    }
    // Staff match-day calls for the player's side: rested players, the
    // chosen goalkeeper, promised starts.
    if career.manages(club_id) {
        super::duties::matchday::apply_lineup(world, career, club_id, &slots, &mut starters, &mut bench, bench_limit);
    }

    let by_id = |id: Id| squad.iter().find(|p| p.id == id).copied();
    let position_base_plans = tactic.slot_plans();
    let mut plans = tactic.effective_plans(&starters);
    if !career.manages(club_id) {
        let players: Vec<Option<&Player>> = starters.iter().map(|s| s.and_then(by_id)).collect();
        ai_roles(&mut plans, &slots, &players);
    }
    // A manager who knows set pieces works out routines for his eleven.
    let mut set_pieces = tactic.set_pieces;
    let mut takers = tactic.takers;
    let mut drill = crate::matchsim::Drill::default();
    let club_manager = world.club_staff(club_id).find(|s| s.role == crate::model::StaffRole::Manager);
    if !career.manages(club_id) && set_pieces.routines.is_empty() {
        if club_manager.is_some_and(|m| m.attributes.set_pieces >= 75) {
            let eleven: Vec<(crate::tactics::Slot, &Player)> =
                starters.iter().enumerate().filter_map(|(i, s)| s.and_then(by_id).map(|p| (slots[i], p))).collect();
            let pre_slots: Vec<crate::tactics::Slot> = eleven.iter().map(|(s, _)| *s).collect();
            let k_of = |id: Id| eleven.iter().position(|(_, p)| p.id == id).map(|k| k as u8);
            let (sp, tk, _) = super::tactics_lab::recommend(&eleven, &pre_slots, &k_of);
            set_pieces = sp;
            takers = tk;
            // Routines worked out but trained like any club's: as drilled as a
            // new tactic is on the training ground.
            drill.set_pieces = 0.8;
        }
    }
    if career.manages(club_id) && set_pieces.routines.is_empty() {
        if let Some(sp) = super::duties::matchday::routines_for(world, career) {
            set_pieces = sp;
            drill.set_pieces = 0.8;
        }
    }
    // Players who will not do as told drop the instruction (all teams in active leagues).
    let refused = if career.manages(club_id) || super::profile::is_active(world, career, club_id) {
        super::will::apply(world, career, club_id, &slots, &mut plans, &tactic.instructions, &takers, &starters)
    } else {
        Vec::new()
    };
    let mut sheet_slots = Vec::new();
    let mut sheet_oop = Vec::new();
    let mut sheet_plans = Vec::new();
    let mut sheet_position_plans = Vec::new();
    let mut sheet_starters: Vec<MatchPlayer> = Vec::new();
    for (i, s) in starters.iter().enumerate() {
        if let Some(p) = s.and_then(by_id) {
            sheet_slots.push(slots[i]);
            sheet_oop.push(oop[i]);
            sheet_plans.push(plans[i].clone());
            sheet_position_plans.push(position_base_plans[i].clone());
            let mut mp = match_player(p, condition(career, p.id), i as u8 + 1);
            if refused.iter().any(|o| o.player == p.id && o.refuse == super::will::Refuse::SubReluctance) {
                mp.sub_reluctant = true;
            }
            if career.manages(club_id) {
                if let Some(imps) = career.talk.coaching_imprints.get(&p.id) {
                    mp.imprints = imps.clone();
                }
            }
            sheet_starters.push(mp);
        }
    }
    // SetPieceEgo: a star attacker who doesn't trust the boss pulls rank on
    // penalties / direct free kicks when trust is low or no taker is locked.
    if let Some(ego) = refused.iter().find(|o| o.refuse == super::will::Refuse::SetPieceEgo) {
        let pen_first = takers.penalty_list().first().copied();
        if pen_first.is_none() || (pen_first != Some(ego.player) && ego.trust < 15) {
            takers.penalties = Some(ego.player);
            takers.penalty_order.retain(|id| *id != ego.player);
            takers.penalty_order.insert(0, ego.player);
        }
        let fk_left = takers.free_kick_taker(false);
        let fk_right = takers.free_kick_taker(true);
        if (fk_left.is_none() && fk_right.is_none()) || (fk_left != Some(ego.player) && fk_right != Some(ego.player) && ego.trust < 0) {
            takers.free_kicks = Some(ego.player);
            if ego.trust < 0 {
                if takers.free_kicks_left.is_some() {
                    takers.free_kicks_left = Some(ego.player);
                }
                if takers.free_kicks_right.is_some() {
                    takers.free_kicks_right = Some(ego.player);
                }
            }
        }
    }
    let mut match_plan = tactic.match_plan.in_use();
    // Plan B and Plan C: the saved tactics the plan switches to.
    if let Some(cs) = career.clubs.get(&club_id) {
        for rule in &mut match_plan.rules {
            let Some(name) = rule.then.tactic.clone() else { continue };
            rule.then.switch = cs.saved_tactics.iter().find(|s| s.name == name).map(|s| {
                Box::new(crate::tactics::TacticSwitch {
                    name: name.clone(),
                    formation: s.tactic.formation.clone(),
                    instructions: s.tactic.instructions.clone(),
                    slots: s.tactic.slots(),
                    plans: s.tactic.slot_plans(),
                })
            });
        }
    }
    // Role chemistry: pairs that click lift each other, clashes cost both.
    let links = crate::tactics::chemistry::links(&sheet_slots, &sheet_oop, &sheet_plans);
    for (k, d) in crate::tactics::chemistry::effects(&links, sheet_starters.len()).into_iter().enumerate() {
        if d != 0 {
            let a = &mut sheet_starters[k].attributes;
            let shift = |v: u8| (i16::from(v) + d).clamp(1, 99) as u8;
            a.teamwork = shift(a.teamwork);
            a.off_ball = shift(a.off_ball);
        }
    }
    let ai = if career.manages(club_id) {
        let assman = world
            .club_staff(club_id)
            .find(|s| s.role == crate::model::StaffRole::AssistantManager)
            .or_else(|| super::tactics_lab::tactical_advisor(world, club_id).0);
        match assman {
            Some(s) => {
                let tac = ((u16::from(s.attributes.tactical) + u16::from(s.attributes.judging_ability)) / 2).clamp(15, 99) as u8;
                let (risk, flexibility) = ai_temperament(s);
                crate::matchsim::AiCoach { tactical: tac, risk, flexibility, stakes: 0 }
            }
            None => crate::matchsim::AiCoach { tactical: 30, risk: 0.5, flexibility: 0.4, stakes: 0 },
        }
    } else {
        match club_manager {
            Some(m) => {
                let (risk, flexibility) = ai_temperament(m);
                crate::matchsim::AiCoach { tactical: m.attributes.tactical.max(1), risk, flexibility, stakes: 0 }
            }
            None => crate::matchsim::AiCoach::default(),
        }
    };
    match_plan.touchline = super::duties::matchday::touchline(world, career, club_id);
    let sheet_bench = bench
        .iter()
        .filter_map(|&id| by_id(id))
        .enumerate()
        .map(|(i, p)| {
            let mut mp = match_player(p, condition(career, p.id), 12 + i as u8);
            if career.manages(club_id) {
                if let Some(imps) = career.talk.coaching_imprints.get(&p.id) {
                    mp.imprints = imps.clone();
                }
            }
            mp
        })
        .collect();
    let manager_name = if career.manages(club_id) {
        super::roles::me(career)
            .map(|w| crate::talk::name(world, career, w))
            .or_else(|| career.profile.name())
    } else {
        club_manager.map(|m| m.person.full_name())
    };
    let captain_id = takers
        .captain
        .filter(|id| sheet_starters.iter().any(|p| p.id == *id))
        .or_else(|| {
            super::pds::captain_of(world, career, club_id)
                .map(|(id, _)| id)
                .filter(|id| sheet_starters.iter().any(|p| p.id == *id))
        });
    let (changes_in, changes_out) = career
        .season
        .fixtures
        .iter()
        .filter(|f| (f.home == club_id || f.away == club_id) && f.result.as_ref().is_some_and(|r| !r.players.is_empty()))
        .max_by_key(|f| (f.date, f.id))
        .map(|last_f| {
            let last_side = u8::from(last_f.away == club_id);
            let prev_ids: Vec<Id> = last_f
                .result
                .as_ref()
                .unwrap()
                .players
                .iter()
                .filter(|rp| rp.team() == last_side && rp.started())
                .map(|rp| rp.id())
                .collect();
            if prev_ids.is_empty() {
                return (Vec::new(), Vec::new());
            }
            let curr_ids: Vec<Id> = sheet_starters.iter().map(|p| p.id).collect();
            let incoming: Vec<String> = sheet_starters
                .iter()
                .filter(|p| !prev_ids.contains(&p.id))
                .map(|p| p.name.clone())
                .collect();
            let outgoing: Vec<String> = prev_ids
                .iter()
                .filter(|id| !curr_ids.contains(id))
                .filter_map(|&id| world.player(id).map(|p| p.person.full_name()))
                .collect();
            (incoming, outgoing)
        })
        .unwrap_or_default();
    let kit = if away { &club.away_kit } else { &club.home_kit };
    TeamSheet {
        club_id,
        name: club.name.clone(),
        short_name: club.short_name.clone(),
        kit_primary: kit.primary.clone(),
        kit_secondary: kit.secondary.clone(),
        kit: SheetKit::of(kit, &kit_design::keeper(club), crest_seed32(club.crest_seed)),
        formation,
        instructions: tactic.instructions,
        slots: sheet_slots,
        starters: sheet_starters,
        bench: sheet_bench,
        plans: sheet_plans,
        position_plans: sheet_position_plans,
        personalized: tactic.personalized,
        takers,
        oop_slots: sheet_oop,
        set_pieces,
        opposition: tactic.opposition,
        match_plan,
        drill,
        pds: Default::default(),
        ai,
        refused_orders: refused
            .iter()
            .filter(|o| o.refuse != super::will::Refuse::SubReluctance)
            .map(|o| (o.player, o.instruction.to_string()))
            .collect(),
        manager_name,
        captain_id,
        changes_in,
        changes_out,
    }
}

/// True when the slot's player is a goalkeeper in a goalkeeper slot or an
/// outfielder elsewhere (used by line-up validation in the UI).
pub fn fits(position: Position, player: &Player) -> bool {
    (position == Position::GK) == (player.position == Position::GK)
}

#[cfg(test)]
mod ai_tests {
    use super::*;
    use crate::career::{new_career, Seat};
    use crate::Pack;

    #[test]
    fn ai_managers_plan_adapt_and_detail_by_knowledge() {
        let pack = Pack::england();
        let mut world = crate::generate(&pack, 7);
        let clubs = world.competitions.iter().find(|c| c.tier == Some(1)).unwrap().club_ids.clone();
        let career = new_career(&mut world, clubs[0], Seat::club(false, true)).unwrap();
        let other = clubs[1];
        let t = ai_tactic(&world, other);
        assert!(!t.match_plan.rules.is_empty(), "every AI manager brings a match plan");
        // Knowledge decides the detail and how much they adapt.
        let m = world.staff.iter().position(|s| s.club_id == Some(other) && s.role == crate::model::StaffRole::Manager).unwrap();
        world.staff[m].attributes.tactical = 30;
        assert_eq!(ai_tactic(&world, other).instructions.advanced.changed(), 0);
        let mut low = build_sheet(&world, &career, other, false);
        let before = low.clone();
        let opp = build_sheet(&world, &career, clubs[0], true);
        adapt_to_opponent(&world, &mut low, &opp);
        assert_eq!(low, before, "a manager without tactical knowledge changes nothing");
        world.staff[m].attributes.tactical = 90;
        assert!(ai_tactic(&world, other).instructions.advanced.changed() > 0);
        let mut high = build_sheet(&world, &career, other, false);
        adapt_to_opponent(&world, &mut high, &opp);
        assert!(high.opposition.iter().any(|o| o.player.is_some()), "a knowledgeable manager marks their danger man");
        // Experimenting managers change style over the seasons; others keep theirs.
        world.staff[m].personality.curiosity = 90;
        world.staff[m].personality.adaptability = 90;
        let styles: std::collections::BTreeSet<_> = (2030..2034).map(|y| ai_tactic_in(&world, other, y).style).collect();
        let n = styles::styles_for(world.staff[m].preferred_style).len();
        assert!(n < 2 || styles.len() > 1);
        world.staff[m].personality.curiosity = 10;
        let styles: std::collections::BTreeSet<_> = (2030..2034).map(|y| ai_tactic_in(&world, other, y).style).collect();
        assert_eq!(styles.len(), 1);
    }
}

/// A national team's sheet: the coach's tactic and the best available
/// eleven from the players he called up. `kit` is the shirt (primary,
/// secondary). National teams have no club, so `club_id` is 0.
pub(crate) fn national_sheet(
    world: &World,
    career: &Career,
    name: &str,
    code: &str,
    squad_ids: &[Id],
    coach: Option<&crate::model::Staff>,
    kit: (&str, &str),
    extra: &[Player],
) -> TeamSheet {
    let tactic = match coach {
        Some(m) => ai_tactic_for(m, career.season.year),
        None => Tactic::new("4-4-2", Instructions::balanced()),
    };
    let ai = match coach {
        Some(m) => {
            let (risk, flexibility) = ai_temperament(m);
            crate::matchsim::AiCoach { tactical: m.attributes.tactical.max(1), risk, flexibility, stakes: 0 }
        }
        None => crate::matchsim::AiCoach::default(),
    };
    squad_sheet(world, career, (name, code, 0), squad_ids, tactic, ai, kit, extra)
}

/// A side picked from a list of players (a national team, a youth side):
/// the best eleven for the tactic, the rest on the bench, shirts numbered
/// in squad order. `who` is the name, short name and club (0 for none).
/// `extra` holds players picked who are not in the world (a nation's
/// stand-ins).
pub(crate) fn squad_sheet(
    world: &World,
    career: &Career,
    who: (&str, &str, Id),
    squad_ids: &[Id],
    tactic: Tactic,
    ai: crate::matchsim::AiCoach,
    kit: (&str, &str),
    extra: &[Player],
) -> TeamSheet {
    let slots = tactic.slots();
    let oop = tactic.oop_slots();
    let squad: Vec<&Player> = squad_ids.iter().filter_map(|id| world.player(*id).or_else(|| extra.iter().find(|p| p.id == *id))).collect();
    let fit = |id: Id| career.players.get(&id).map(|s| s.injury_days == 0 && s.global_ban == 0).unwrap_or(true);
    let auto = auto_select_slots(&slots, &squad, fit, |id| condition(career, id));
    let by_id = |id: Id| squad.iter().find(|p| p.id == id).copied();
    let mut plans = tactic.slot_plans();
    let players: Vec<Option<&Player>> = auto.starters.iter().map(|s| s.and_then(by_id)).collect();
    ai_roles(&mut plans, &slots, &players);
    let mut sheet_slots = Vec::new();
    let mut sheet_oop = Vec::new();
    let mut sheet_plans = Vec::new();
    let mut starters = Vec::new();
    for (i, s) in auto.starters.iter().enumerate() {
        if let Some(p) = s.and_then(by_id) {
            sheet_slots.push(slots[i]);
            sheet_oop.push(oop[i]);
            sheet_plans.push(plans[i].clone());
            starters.push(match_player(p, condition(career, p.id), i as u8 + 1));
        }
    }
    let bench = auto.bench.iter().filter_map(|&id| by_id(id)).enumerate().map(|(i, p)| match_player(p, condition(career, p.id), 12 + i as u8)).collect();
    let captain_id = tactic.takers.captain;
    let mut sheet = TeamSheet {
        club_id: who.2,
        name: who.0.to_string(),
        short_name: who.1.to_string(),
        kit_primary: kit.0.to_string(),
        kit_secondary: kit.1.to_string(),
        kit: Default::default(),
        formation: tactic.formation.clone(),
        instructions: tactic.instructions,
        slots: sheet_slots,
        starters,
        bench,
        plans: sheet_plans,
        position_plans: Vec::new(),
        personalized: Vec::new(),
        takers: tactic.takers,
        oop_slots: sheet_oop,
        set_pieces: tactic.set_pieces,
        opposition: tactic.opposition,
        match_plan: tactic.match_plan.in_use(),
        drill: Default::default(),
        pds: Default::default(),
        ai,
        refused_orders: Vec::new(),
        manager_name: None,
        captain_id,
        changes_in: Vec::new(),
        changes_out: Vec::new(),
    };
    // Shirt numbers are the side's own: 1 upwards in squad order.
    for p in sheet.starters.iter_mut().chain(sheet.bench.iter_mut()) {
        p.number = squad_ids.iter().position(|id| *id == p.id).map(|k| k as u8 + 1).unwrap_or(p.number);
    }
    sheet
}

/// Matchday bench size for a competition: derived from
/// `CompetitionRules::matchday_squad` minus 11 starters when configured,
/// otherwise the standard `tactics::BENCH_SIZE()`.
pub fn bench_size_for(world: &World, comp: Option<Id>) -> usize {
    comp.and_then(|cid| world.competition(cid))
        .and_then(|c| c.record.rules.matchday_squad)
        .filter(|&n| n > 11)
        .map(|n| usize::from(n - 11).clamp(1, 15))
        .unwrap_or_else(crate::tactics::BENCH_SIZE)
}
