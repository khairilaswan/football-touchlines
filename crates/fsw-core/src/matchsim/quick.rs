//! The fast statistical match model, used for every fixture the player does
//! not watch. It reads the same team sheets as the full engine and returns
//! the same outcome shape (without a replay).
//!
//! Before you change anything here, read `docs/match-engine/RULES.md`.
//! Its strength curve is part of the paused balancing work, it shares the
//! work-based fitness drain with the engine, and it is never pushed to main
//! without a pull request.

use super::*;
use crate::model::Position::*;
use crate::rng::Rng;
use crate::tactics::roles::{default_role, rating_from};
use crate::tactics::{
    Amount, Behaviour, BuildUp, DefendZone, Distribution, Focus, MarkingScheme, OnLoss, OnWin, Overload, OwnBox, PlanPreset, PostFocus, PressZone, Slot,
};
use crate::worldgen::ability_for;

crate::knobs! {
    KNOBS in "quick", group "match", section "Instant results";
    /// Expected goals for each side between two equal teams, before home advantage and form.
    BASE_XG: f64 = 1.35;
    /// Goal-expectation ratio per point of team-strength difference.
    STRENGTH_K: f64 = 0.065;
}

fn poisson(rng: &mut Rng, lambda: f64) -> u8 {
    let l = (-lambda).exp();
    let mut k = 0u8;
    let mut p = 1.0;
    loop {
        p *= rng.f64();
        if p <= l || k >= 15 {
            return k;
        }
        k += 1;
    }
}

/// Effective ability in `pos`, anchored to the player's true overall `ability`
/// when set so specialized real-database stars are not under-rated by generic
/// attribute weights, while preserving live PDS form deltas and out-of-position
/// attribute drop-off.
fn anchored_ability(p: &MatchPlayer, pos: Position) -> f64 {
    let attr_rating = f64::from(ability_for(pos, &p.attributes));
    if p.ability == 0 {
        return attr_rating;
    }
    let pds_delta = match &p.pds.base {
        Some(orig) => attr_rating - f64::from(ability_for(pos, orig)),
        None => 0.0,
    };
    let pos_delta = if pos == p.natural_position {
        0.0
    } else {
        let nat_attr = f64::from(ability_for(p.natural_position, &p.attributes));
        (attr_rating - nat_attr).min(4.0)
    };
    let anchored = (f64::from(p.ability) + pds_delta + pos_delta).clamp(1.0, 115.0);
    anchored.max(attr_rating)
}

fn player_rating(p: &MatchPlayer, slot: &Slot, fitness: f32) -> f64 {
    let base = anchored_ability(p, slot.position);
    let familiar = if p.natural_position == slot.position {
        0.0
    } else if p.natural_position == GK || slot.position == GK {
        35.0
    } else {
        5.0
    };
    let nf_raw = if p.attributes.natural_fitness > 0 { p.attributes.natural_fitness } else { p.attributes.stamina };
    let stam = f64::from(p.attributes.stamina) / 100.0;
    let nf = f64::from(nf_raw) / 100.0;
    let energy_cap = (f64::from(fitness) + f64::from(super::engine::energy::CAP_HEADROOM())).clamp(0.15, 1.0);
    let impact = f64::from(super::engine::energy::MOVEMENT_IMPACT() + super::engine::energy::PHYSICAL_IMPACT());
    let cycle = if impact > 0.0 {
        1.0 + 0.04 * (0.5 * stam + 0.5 * nf - 0.55) * energy_cap
    } else {
        1.0
    };
    (base - familiar) * f64::from(super::engine::fatigue_factor(fitness)) * cycle
}

/// The running an ordinary shift in a position brings, as the full engine
/// plays it on Auto: kilometres per minute, and the mean of (speed - 4 m/s)
/// squared (how much of it is fast).
fn shift(pos: Position) -> (f32, f32) {
    match pos {
        GK => (0.035, 0.021),
        CB => (0.101, 0.150),
        LB | RB => (0.117, 0.280),
        DM => (0.119, 0.347),
        CM => (0.125, 0.414),
        AM => (0.138, 0.597),
        LW | RW => (0.137, 0.676),
        ST => (0.143, 0.826),
    }
}

/// Condition a player loses per minute in a position: the engine's
/// work-based drain fed an ordinary shift there, run harder or easier by
/// his work rate and the effort asked of the side. `luck` is how much more
/// or less than usual the game asks of him.
fn drain_rate(p: &MatchPlayer, pos: Position, sheet: &TeamSheet, heat: f32, luck: f32) -> f32 {
    let (km, fast2) = shift(pos);
    let effort = match sheet.instructions.advanced.energy_effort {
        Amount::Less => -1,
        Amount::Standard => 0,
        Amount::More => 1,
    };
    let g = super::engine::graft_for(f32::from(p.attributes.work_rate) / 100.0, effort) - 1.0;
    // Working harder adds a little distance and a lot of fast running.
    let km = km * (1.0 + 0.35 * g);
    let fast2 = fast2 * (1.0 + 2.7 * g).max(0.2);
    let stamina = (f32::from(p.attributes.stamina) / 100.0).min(1.3);
    let pressing = f32::from(sheet.instructions.pressing) / 100.0;
    super::engine::work_drain(pos == GK, pressing, km, fast2, stamina, heat) * luck
}

struct Strength {
    attack: f64,
    defence: f64,
    midfield: f64,
}

/// A side's strength from the players on the pitch and how tired they are.
fn strength<'a>(xi: impl Iterator<Item = (Slot, &'a MatchPlayer, f32)>) -> Strength {
    let (mut att, mut def, mut mid) = ((0.0, 0.0), (0.0, 0.0), (0.0, 0.0));
    let mut n = 0usize;
    for (slot, p, fitness) in xi {
        n += 1;
        let r = player_rating(p, &slot, fitness);
        let (wa, wd, wm) = match slot.position {
            GK => (0.0, 2.5, 0.0),
            CB => (0.2, 1.5, 0.3),
            LB | RB => (0.5, 1.0, 0.5),
            DM => (0.4, 1.0, 1.0),
            CM => (0.7, 0.6, 1.2),
            AM => (1.2, 0.2, 1.0),
            LW | RW => (1.3, 0.2, 0.6),
            ST => (1.6, 0.1, 0.3),
        };
        att = (att.0 + r * wa, att.1 + wa);
        def = (def.0 + r * wd, def.1 + wd);
        mid = (mid.0 + r * wm, mid.1 + wm);
    }
    // A side with fewer than eleven players is weaker everywhere.
    let missing = 11usize.saturating_sub(n) as f64 * 3.0;
    let avg = |(s, w): (f64, f64)| if w > 0.0 { s / w - missing } else { 20.0 };
    Strength { attack: avg(att), defence: avg(def), midfield: avg(mid) }
}

/// The behaviour of a sheet's slot (neutral when there is no plan).
fn behaviour(sheet: &TeamSheet, k: usize) -> Behaviour {
    let slot = slot_of(sheet, k);
    match sheet.plans.get(k) {
        Some(plan) if sheet.plans.len() == sheet.slots.len() => {
            let oop = sheet.oop_slot(k).position;
            Behaviour::for_shape(slot.position, oop, &plan.valid_for_shape(slot.position, oop))
        }
        _ => Behaviour::neutral(slot.position),
    }
}

/// What a side's tactics are worth against this opponent: a multiplier on
/// its own chances and one on the opponent's. Both are 1 for two neutral
/// tactics; each effect is small, so ability still decides most matches.
fn tactical(sheet: &TeamSheet, opp: &TeamSheet) -> (f64, f64) {
    // Phase setups are blended into one set of instructions, weighted by how
    // long a match spends in each phase.
    let (sb, ob);
    let sheet = match blended(sheet) {
        Some(b) => {
            sb = b;
            &sb
        }
        None => sheet,
    };
    let opp = match blended(opp) {
        Some(b) => {
            ob = b;
            &ob
        }
        None => opp,
    };
    let n = |v: u8| (f64::from(v) - 50.0) / 50.0;
    let (i, o) = (&sheet.instructions, &opp.instructions);
    let (mut att, mut conc) = (1.0f64, 1.0f64);
    // Roles that suit the players help; roles they cannot play hurt.
    let (mut fit_ip, mut fit_oop, mut count) = (0.0f64, 0.0f64, 0.0f64);
    if sheet.plans.len() == sheet.slots.len() {
        for (k, (p, slot)) in sheet.starters.iter().zip(&sheet.slots).enumerate() {
            let plan = &sheet.plans[k];
            let standard = default_role(slot.position);
            let base = f64::from(rating_from(&p.attributes, standard));
            if plan.role != standard {
                fit_ip += f64::from(rating_from(&p.attributes, plan.role)) - base;
            }
            let oop = plan.oop(sheet.oop_slot(k).position);
            if oop != standard {
                fit_oop += f64::from(rating_from(&p.attributes, oop)) - base;
            }
            count += 1.0;
        }
    }
    if count > 0.0 {
        att *= 1.0 + (fit_ip / count / 100.0).clamp(-0.06, 0.06);
        conc *= 1.0 - (fit_oop / count / 100.0).clamp(-0.06, 0.06);
    }
    let avg = |sheet: &TeamSheet, f: &dyn Fn(&MatchPlayer) -> u8, pos: &dyn Fn(Position) -> bool| {
        let v: Vec<f64> = sheet.starters.iter().zip(&sheet.slots).filter(|(_, s)| pos(s.position)).map(|(p, _)| f64::from(f(p)) / 100.0).collect();
        if v.is_empty() {
            0.6
        } else {
            v.iter().sum::<f64>() / v.len() as f64
        }
    };
    // Pressing hurts sides who are poor on the ball.
    let tech =
        avg(opp, &|p| ((u16::from(p.attributes.passing) + u16::from(p.attributes.first_touch) + u16::from(p.attributes.composure)) / 3) as u8, &|_| true);
    let press = n(i.pressing) * (0.6 + 0.4 * f64::from(i.engagement) / 100.0);
    conc *= 1.0 - 0.05 * press * ((0.7 - tech) * 4.0).clamp(-1.0, 1.0);
    att *= 1.0 + 0.02 * press;
    // A high line against quick forwards is a risk, against slow ones safe.
    let pace = avg(opp, &|p| p.attributes.pace, &|pos| matches!(pos, ST | LW | RW | AM));
    conc *= 1.0 + 0.06 * n(i.line_height) * ((pace - 0.62) * 5.0).clamp(-1.0, 1.0);
    // Direct balls are worth more against a high line.
    att *= 1.0 + 0.04 * n(i.directness).max(0.0) * n(o.line_height);
    // A low block concedes less and creates less.
    let block = n(i.engagement);
    conc *= 1.0 + 0.04 * block;
    att *= 1.0 + 0.03 * block;
    // Counter-attacks feed on opponents who commit players forward.
    if i.on_win == OnWin::Counter {
        att *= 1.0 + 0.05 * n(o.mentality).max(0.0);
    }
    if i.on_loss == OnLoss::CounterPress {
        conc *= 0.98;
        att *= 1.01;
    }
    // Pressing the keeper's short options catches sides who build short.
    if i.prevent_short_gk && (o.distribution == Distribution::Short || o.build_up == BuildUp::PlayThrough) {
        att *= 1.03;
    }
    // Going long avoids a hard press.
    if i.build_up == BuildUp::Bypass {
        conc *= 1.0 - 0.03 * n(o.pressing).max(0.0);
    }
    let (a2, c2) = detailed(sheet, opp, &avg);
    (att * a2, conc * c2)
}

/// A sheet with its phase setups blended into the team instructions; `None`
/// when it has none.
fn blended(sheet: &TeamSheet) -> Option<TeamSheet> {
    if sheet.instructions.phases.is_empty() {
        return None;
    }
    Some(TeamSheet { instructions: sheet.instructions.blended(), ..sheet.clone() })
}

/// The detailed instructions, player instructions, match plan, set-piece
/// work and how well drilled the side is. Each effect is small.
fn detailed(sheet: &TeamSheet, opp: &TeamSheet, avg: &dyn Fn(&TeamSheet, &dyn Fn(&MatchPlayer) -> u8, &dyn Fn(Position) -> bool) -> f64) -> (f64, f64) {
    let n = |v: u8| (f64::from(v) - 50.0) / 50.0;
    let (i, o) = (&sheet.instructions, &opp.instructions);
    let (a, oa) = (&i.advanced, &o.advanced);
    let (mut att, mut conc) = (1.0f64, 1.0f64);
    let lean = |v: i8| f64::from(v.signum());
    // ----- in possession
    match a.switch_play {
        Amount::More => att *= 1.0 + 0.01 + 0.015 * lean(oa.compactness).max(0.0),
        Amount::Less => att *= 0.995,
        Amount::Standard => {}
    }
    if a.half_spaces {
        att *= 1.012 + 0.01 * lean(oa.defensive_width).max(0.0);
    }
    if a.third_man_runs {
        let movement = avg(sheet, &|p| p.attributes.off_ball, &|pos| matches!(pos, CM | AM | ST | LW | RW));
        att *= 1.0 + 0.02 * (movement - 0.5);
        conc *= 1.004;
    }
    if a.overload != Overload::None {
        att *= 1.01;
        conc *= 1.008;
        if a.overload == Overload::Centre && oa.defend_zone == DefendZone::Centre {
            att *= 0.99;
        }
    }
    if a.cutbacks {
        att *= if oa.track_runners { 1.002 } else { 1.015 };
    }
    if a.late_runs {
        att *= 1.008;
    }
    match a.box_presence {
        Amount::More => {
            att *= 1.02;
            conc *= 1.015;
        }
        Amount::Less => {
            att *= 0.98;
            conc *= 0.99;
        }
        Amount::Standard => {}
    }
    if a.post_focus != PostFocus::Any {
        let heading = avg(sheet, &|p| p.attributes.heading, &|pos| matches!(pos, ST | CB));
        att *= 1.002 + 0.02 * (heading - 0.6);
    }
    if a.play_for_set_pieces {
        let heading = avg(sheet, &|p| p.attributes.heading, &|_| true);
        att *= 1.0 + 0.06 * (heading - 0.55);
    }
    if a.keeper_in_build_up {
        let kicking = avg(sheet, &|p| p.attributes.kicking, &|pos| pos == GK);
        conc *= 1.003 + 0.03 * (0.6 - kicking) * n(o.pressing).max(0.0).max(0.3);
        att *= 1.003;
    }
    if a.drop_midfielder {
        // An extra man at the back: safer against a press, one fewer in midfield.
        conc *= 0.998 - 0.015 * n(o.pressing).max(0.0);
        att *= 0.997;
    }
    // ----- out of possession
    let c = lean(a.compactness);
    conc *= 1.0 - 0.012 * c + 0.015 * c.max(0.0) * n(o.width).max(0.0);
    let v = lean(a.vertical_compactness);
    conc *= 1.0 - 0.008 * v;
    att *= 1.0 - 0.004 * v;
    conc *= 1.0 + 0.006 * lean(a.defensive_width) * if o.focus == Focus::Centre { 1.0 } else { -0.5 };
    if a.rest_defence > 0 {
        let extra = f64::from(a.rest_defence) - 3.0;
        conc *= 1.0 - 0.01 * extra;
        att *= 1.0 - 0.01 * extra;
    }
    if !a.painted.press.is_empty() {
        // Painted press zones: pressing where the opponent plays pays.
        let (wide, high) = crate::tactics::zones::shape_of(&a.painted.press);
        let theirs = match o.focus {
            Focus::Flanks | Focus::Left | Focus::Right => wide,
            Focus::Centre => 1.0 - wide,
            Focus::Mixed => 0.5,
        };
        conc *= 1.0 - 0.012 * (theirs - 0.4);
        att *= 1.0 + 0.01 * (high - 0.4);
    } else if a.press_zone != PressZone::Everywhere {
        let matches_them = match (a.press_zone, o.focus) {
            (PressZone::Wide, Focus::Flanks | Focus::Left | Focus::Right) | (PressZone::Central, Focus::Centre) => 1.0,
            _ => -0.4,
        };
        conc *= 1.0 - 0.01 * matches_them;
    }
    let triggers =
        [a.trigger_back_pass, a.trigger_touchline, a.trigger_poor_touch, a.trigger_sideways, a.trigger_full_back].iter().filter(|&&t| t).count() as f64;
    // Partnerships: players who know each other's game combine a little better.
    att *= 1.0 + 0.002 * a.partnerships.len() as f64;
    if triggers > 0.0 {
        let tech = avg(opp, &|p| p.attributes.first_touch, &|_| true);
        att *= 1.0 + 0.004 * triggers * (1.0 + (0.65 - tech) * 3.0).max(0.0);
        conc *= 1.0 + 0.002 * triggers;
    }
    if a.counter_press_secs != 0 && i.on_loss == OnLoss::CounterPress {
        let s = (f64::from(a.counter_press_secs) - 5.0) / 5.0;
        att *= 1.0 + 0.01 * s;
        conc *= 1.0 + 0.008 * s;
    }
    match a.marking {
        MarkingScheme::Man => {
            let mobility = avg(opp, &|p| p.attributes.off_ball, &|pos| matches!(pos, ST | AM | LW | RW));
            conc *= 1.002 + 0.04 * (mobility - 0.6);
            att *= 0.998;
        }
        MarkingScheme::Zonal => {
            let positioning = avg(sheet, &|p| p.attributes.positioning, &|pos| matches!(pos, CB | LB | RB | DM));
            conc *= 0.998 + 0.04 * (0.6 - positioning);
        }
        MarkingScheme::Mixed => {}
    }
    if a.double_wide {
        conc *= if matches!(o.focus, Focus::Flanks | Focus::Left | Focus::Right) { 0.985 } else { 1.004 };
    }
    if a.track_runners {
        conc *= if oa.cutbacks || oa.late_runs { 0.985 } else { 0.996 };
    }
    if !a.painted.protect.is_empty() {
        let (wide, _) = crate::tactics::zones::shape_of(&a.painted.protect);
        let theirs = match o.focus {
            Focus::Flanks | Focus::Left | Focus::Right => wide,
            Focus::Centre => 1.0 - wide,
            Focus::Mixed => 0.5,
        };
        conc *= 1.0 - 0.012 * (theirs - 0.4);
    }
    // Keeper distribution.
    match i.distribution {
        Distribution::QuickThrow => att *= 1.004 + 0.012 * n(o.mentality).max(0.0),
        Distribution::TargetMan => {
            let air = avg(sheet, &|p| ((u16::from(p.attributes.heading) + u16::from(p.attributes.strength)) / 2) as u8, &|pos| pos == ST);
            att *= 1.0 + 0.03 * (air - 0.6);
            conc *= 1.002;
        }
        _ => {}
    }
    match a.defend_zone {
        DefendZone::Box => {
            conc *= 0.99;
            att *= 0.99;
        }
        DefendZone::Flanks => conc *= if matches!(o.focus, Focus::Flanks | Focus::Left | Focus::Right) { 0.985 } else { 1.005 },
        DefendZone::Centre => conc *= if o.focus == Focus::Centre { 0.985 } else { 1.005 },
        DefendZone::Balanced => {}
    }
    // Clearing from the own box gives fewer goals away from mistakes, and
    // gives the ball away more; playing it out the other way round.
    match a.own_box {
        OwnBox::Clear => {
            conc *= 0.996;
            att *= 0.997;
        }
        OwnBox::PlayOut => {
            conc *= 1.004;
            att *= 1.003;
        }
        OwnBox::Balanced => {}
    }
    // ----- player instructions
    if sheet.plans.len() == sheet.slots.len() {
        for k in 0..sheet.slots.len() {
            let b = behaviour(sheet, k);
            att *= 1.0 + 0.004 * f64::from(b.through - 1.0) / 0.3;
            if b.cutback || b.weak_side || b.third_man || b.half_space {
                att *= 1.003;
            }
            if b.stay_back {
                att *= 0.997;
                conc *= 0.996;
            }
            if b.press_player.is_some() || b.shadow_playmaker {
                conc *= 0.997;
                att *= 0.998;
            }
            if b.protect.is_some() || b.cover_full_back {
                conc *= 0.997;
            }
            if b.zone.is_some() {
                att *= 0.999;
            }
            if b.run.is_some() {
                att *= 1.003;
                conc *= 1.001;
            }
            if let Some(c) = sheet.plans.get(k).and_then(|p| p.custom.as_ref()) {
                let t = &c.tweaks;
                att *= 1.0 + 0.0015 * f64::from(t.advance + t.runs + t.risk + t.shoot + t.dribble);
                conc *= 1.0 + 0.0015 * f64::from(t.advance + t.runs - t.press);
            }
            // Movement patterns: runners into the box add chances and leave
            // gaps; players who drop in to build make the side safer.
            match b.movement {
                crate::tactics::Movement::None => {}
                crate::tactics::Movement::DropBetweenCentreBacks | crate::tactics::Movement::Shuttle | crate::tactics::Movement::StayCentral => conc *= 0.998,
                crate::tactics::Movement::FreeRoam => {
                    att *= 1.003;
                    conc *= 1.003;
                }
                _ => {
                    att *= 1.002;
                    conc *= 1.001;
                }
            }
            if b.def_movement != crate::tactics::DefMovement::None {
                conc *= 0.998;
            }
        }
    }
    // ----- match plan: chasing makes late goals at both ends likelier,
    // protecting a lead fewer.
    for r in &sheet.match_plan.rules {
        match r.then.preset {
            PlanPreset::ChaseGoal | PlanPreset::PressHigh => {
                att *= 1.006;
                conc *= 1.006;
            }
            PlanPreset::ProtectLead | PlanPreset::SitDeep | PlanPreset::TenMen => {
                att *= 0.996;
                conc *= 0.994;
            }
            _ => {}
        }
    }
    // ----- set pieces
    let sp = &sheet.set_pieces;
    let routines =
        [sp.corner_left, sp.corner_right, sp.free_kick_left, sp.free_kick_right, sp.throw_left, sp.throw_right].iter().filter(|r| r.is_some()).count();
    att *= 1.0 + 0.004 * routines as f64 * f64::from(sheet.drill.set_pieces);
    if opp.set_pieces.wall != 0 {
        att *= 1.0 + 0.003 * (4.0 - f64::from(opp.set_pieces.wall));
    }
    if !sp.assignments.is_empty() {
        conc *= 0.995;
    }
    // ----- how well drilled the side is
    let d = &sheet.drill;
    att *= 0.94 + 0.06 * f64::from((d.in_possession + d.build_up + d.transition) / 3.0);
    conc *= 1.0 + 0.06 * f64::from(1.0 - (d.out_of_possession + d.pressing) / 2.0);
    (att, conc)
}

fn scorer_weight(slot: &Slot, p: &MatchPlayer) -> f64 {
    let pos = match slot.position {
        ST => 6.0,
        LW | RW | AM => 3.0,
        CM => 1.6,
        DM => 0.8,
        LB | RB => 0.6,
        CB => 0.9,
        GK => 0.0,
    };
    pos * (0.4 + f64::from(p.attributes.finishing) / 100.0)
}

fn assist_weight(slot: &Slot, p: &MatchPlayer) -> f64 {
    let pos = match slot.position {
        AM | LW | RW => 3.0,
        CM | ST => 2.0,
        LB | RB => 1.4,
        DM => 1.0,
        CB => 0.4,
        GK => 0.05,
    };
    pos * (0.4 + f64::from(p.attributes.passing.max(p.attributes.crossing)) / 100.0)
}

struct Side<'a> {
    sheet: &'a TeamSheet,
    lines: Vec<PlayerMatchStats>,
    /// Minute each player in `lines` entered the pitch (`Some(0)` for starters, `None` for unused bench).
    sub_on: Vec<Option<u16>>,
    /// Minute each player in `lines` left the pitch (subbed off, sent off, or forced off injured).
    sub_off: Vec<Option<u16>>,
    on_pitch: Vec<(usize, &'a MatchPlayer)>,
}

/// Plays a fixture with the fast model.
pub fn simulate(home: &TeamSheet, away: &TeamSheet, cond: &MatchConditions) -> MatchOutcome {
    let (hb, ab);
    let home = match blended(home) {
        Some(b) => {
            hb = b;
            &hb
        }
        None => home,
    };
    let away = match blended(away) {
        Some(b) => {
            ab = b;
            &ab
        }
        None => away,
    };
    let mut rng = Rng::new(cond.seed ^ 0x9e37_79b9_7f4a_7c15);
    let mh = f64::from(home.instructions.mentality) / 100.0;
    let ma = f64::from(away.instructions.mentality) / 100.0;
    let home_adv = if cond.home_advantage { 1.12 } else { 1.0 };
    let away_adv = if cond.home_advantage { 0.92 } else { 1.0 };
    let weather = match cond.weather {
        Weather::Rain | Weather::Wind => 0.96,
        Weather::Snow => 0.92,
        _ => 1.0,
    };
    // A poor pitch takes a little away from both attacks.
    let gap = (f64::from(super::NEUTRAL_PITCH) - f64::from(cond.pitch.min(100))) / 100.0;
    let weather = weather * (1.0 - 0.15 * gap.max(0.0));
    let (att_h, conc_h) = tactical(home, away);
    let (att_a, conc_a) = tactical(away, home);
    // Each side's chance creation, as expected goals over a full match at
    // the strengths of the two elevens on the pitch now: its attack and
    // midfield against the other's defence and midfield; mentality trades
    // safety for chances.
    let expected = |sh: &Strength, sa: &Strength| -> [f64; 2] {
        let edge_h = (sh.attack - sa.defence) * 0.6 + (sh.midfield - sa.midfield) * 0.4;
        let edge_a = (sa.attack - sh.defence) * 0.6 + (sa.midfield - sh.midfield) * 0.4;
        let xg_h = BASE_XG() * (STRENGTH_K() * edge_h).exp() * home_adv * weather * (0.88 + 0.24 * mh) * (1.06 - 0.12 * (1.0 - ma)) * att_h * conc_a;
        let xg_a = BASE_XG() * (STRENGTH_K() * edge_a).exp() * away_adv * weather * (0.88 + 0.24 * ma) * (1.06 - 0.12 * (1.0 - mh)) * att_a * conc_h;
        [xg_h.clamp(0.15, 4.5), xg_a.clamp(0.15, 4.5)]
    };

    let mut sides: [Side; 2] = [home, away].map(|sheet| {
        let n_starters = sheet.starters.len();
        let n_total = n_starters + sheet.bench.len();
        Side {
            sheet,
            lines: sheet
                .starters
                .iter()
                .chain(&sheet.bench)
                .map(|p| PlayerMatchStats {
                    id: p.id,
                    team: 0,
                    minutes: 0,
                    rating: 6.65,
                    goals: 0,
                    assists: 0,
                    yellow: 0,
                    red: false,
                    injury_days: None,
                    condition_after: p.condition,
                })
                .collect(),
            sub_on: (0..n_total).map(|i| (i < n_starters).then_some(0)).collect(),
            sub_off: vec![None; n_total],
            on_pitch: sheet.starters.iter().enumerate().collect(),
        }
    });
    for (t, side) in sides.iter_mut().enumerate() {
        for l in &mut side.lines {
            l.team = t as u8;
        }
    }
    // What a minute on the pitch takes out of each player (condition_after
    // carries his condition through the match), the same work-based drain as
    // the full engine.
    let heat = if cond.weather == Weather::Hot { super::engine::HEAT_DRAIN() } else { 1.0 } * (1.0 + super::engine::PITCH_DRAIN() * gap.max(0.0) as f32);
    let mut rate: [Vec<f32>; 2] = [vec![0.0; sides[0].lines.len()], vec![0.0; sides[1].lines.len()]];
    for (t, side) in sides.iter().enumerate() {
        for &(si, p) in &side.on_pitch {
            let k = side.lines.iter().position(|l| l.id == p.id).expect("starter has a line");
            rate[t][k] = drain_rate(p, slot_of(side.sheet, si).position, side.sheet, heat, luck(&mut rng));
        }
    }
    let kickoff = [strength_now(&sides[0]), strength_now(&sides[1])];

    let mut events: Vec<MatchEvent> = vec![MatchEvent { minute: 1, stoppage: 0, team: 2, frame: 0, kind: EventKind::Kickoff }];
    let mut goals = [0u8; 2];
    let mut stats = [TeamStats::default(), TeamStats::default()];
    let mut subs_used = [0u8; 2];
    let strict = f64::from(cond.referee_strictness) / 100.0;

    // Build a minute-by-minute script of incidents for each side.
    struct Incident {
        minute: u16,
        team: usize,
        kind: u8, // 0 goal, 1 yellow, 2 red, 3 injury, 4 sub
    }
    let mut incidents: Vec<Incident> = Vec::new();
    for t in 0..2 {
        // A fussy referee books more; one the crowd gets to books the visitors more.
        let r = &cond.referee;
        let fussy = 1.0 + 0.3 * (f64::from(r.whistle) - 50.0) / 50.0;
        let bias = if cond.home_advantage { 0.15 * (f64::from(r.home_bias) - 50.0) / 50.0 } else { 0.0 };
        let lean = if t == 1 { 1.0 + bias } else { 1.0 - bias };
        let aggression = (1.3 + 1.0 * strict) * fussy * lean;
        for _ in 0..poisson(&mut rng, aggression) {
            incidents.push(Incident { minute: rng.range_i64(5, 90) as u16, team: t, kind: 1 });
        }
        if rng.chance(0.025 + 0.02 * strict) {
            incidents.push(Incident { minute: rng.range_i64(20, 90) as u16, team: t, kind: 2 });
        }
        if rng.chance(0.14 * (1.0 + 1.5 * gap).max(0.5)) {
            incidents.push(Incident { minute: rng.range_i64(1, 90) as u16, team: t, kind: 3 });
        }
        // The bench looks over its tired players every few minutes from 55.
        for m in (55u16..=88).step_by(3) {
            incidents.push(Incident { minute: m, team: t, kind: 4 });
        }
    }
    incidents.sort_by_key(|i| (i.minute, i.kind));
    let mut queue = incidents.into_iter().peekable();
    let mut sent_off: [usize; 2] = [0, 0];

    let push = |events: &mut Vec<MatchEvent>, minute: u16, team: usize, kind: EventKind| {
        events.push(MatchEvent { minute, stoppage: 0, team: team as u8, frame: 0, kind });
    };
    let mut half_time_pushed = false;
    // The match in six spells of fifteen minutes. Each spell's chances come
    // from the two sides as they are at its start: tired legs, fresh
    // substitutes and anyone sent off all count.
    let mut clock = 0u16;
    let mut xg = [0.0f64; 2];
    let mut tired_sub_at: [Option<u16>; 2] = [None; 2];
    for spell in 0..6u16 {
        let (from, to) = (spell * 15 + 1, spell * 15 + 15);
        wear(&mut sides, &rate, clock, from - 1);
        clock = from - 1;
        let rates = expected(&strength_now(&sides[0]), &strength_now(&sides[1]));
        let mut now: Vec<Incident> = Vec::new();
        for (t, r) in rates.iter().enumerate() {
            let lambda = r * 15.0 / 90.0;
            xg[t] += lambda;
            for _ in 0..poisson(&mut rng, lambda) {
                now.push(Incident { minute: rng.range_i64(i64::from(from), i64::from(to)) as u16, team: t, kind: 0 });
            }
        }
        while let Some(inc) = queue.next_if(|i| i.minute <= to) {
            now.push(inc);
        }
        now.sort_by_key(|i| (i.minute, i.kind));
        for inc in now {
            wear(&mut sides, &rate, clock, inc.minute);
            clock = clock.max(inc.minute);
            if !half_time_pushed && inc.minute > 45 {
                push(&mut events, 45, 2, EventKind::HalfTime);
                half_time_pushed = true;
            }
            let t = inc.team;
            let side = &mut sides[t];
            match inc.kind {
                0 => {
                    let weights: Vec<f64> =
                        side.on_pitch.iter().map(|&(si, p)| scorer_weight(&slot_of(side.sheet, si), p) * f64::from(behaviour(side.sheet, si).shoot)).collect();
                    if weights.iter().sum::<f64>() <= 0.0 {
                        continue;
                    }
                    let k = rng.weighted_index(&weights);
                    let mut scorer = side.on_pitch[k].1.id;
                    let assist = if rng.chance(0.72) {
                        let aw: Vec<f64> = side
                            .on_pitch
                            .iter()
                            .map(|&(si, p)| {
                                if p.id == scorer {
                                    0.0
                                } else {
                                    let b = behaviour(side.sheet, si);
                                    assist_weight(&slot_of(side.sheet, si), p) * f64::from(b.target.max(b.cross))
                                }
                            })
                            .collect();
                        if aw.iter().sum::<f64>() > 0.0 {
                            Some(side.on_pitch[rng.weighted_index(&aw)].1.id)
                        } else {
                            None
                        }
                    } else {
                        None
                    };
                    let penalty = rng.chance(0.09);
                    if penalty {
                        // The first choice on the pitch takes it.
                        if let Some(id) = side.sheet.takers.penalty_list().into_iter().find(|id| side.on_pitch.iter().any(|(_, p)| p.id == *id)) {
                            scorer = id;
                        }
                    }
                    let assist = assist.filter(|a| *a != scorer);
                    goals[t] += 1;
                    line(side, scorer).goals += 1;
                    line(side, scorer).rating += 1.0;
                    if let Some(a) = assist {
                        line(side, a).assists += 1;
                        line(side, a).rating += 0.6;
                    }
                    let xgv = if penalty { 0.76 } else { 0.1 + rng.f64() as f32 * 0.4 };
                    push(&mut events, inc.minute, t, EventKind::Shot { player: scorer, on_target: true, xg: xgv });
                    push(&mut events, inc.minute, t, EventKind::Goal { scorer, assist, penalty, own_goal: false });
                }
                1 | 2 => {
                    let candidates: Vec<f64> = side
                        .on_pitch
                        .iter()
                        .map(|&(si, p)| {
                            let pos = slot_of(side.sheet, si).position;
                            if pos == GK {
                                0.1
                            } else {
                                let booked = side.lines.iter().any(|l| l.id == p.id && l.yellow > 0);
                                (0.4 + f64::from(p.attributes.aggression) / 100.0) * if booked { 0.2 } else { 1.0 }
                            }
                        })
                        .collect();
                    if candidates.is_empty() {
                        continue;
                    }
                    let k = rng.weighted_index(&candidates);
                    let id = side.on_pitch[k].1.id;
                    let l = line(side, id);
                    let second_yellow = inc.kind == 1 && l.yellow == 1;
                    if inc.kind == 1 {
                        l.yellow += 1;
                        l.rating -= 0.3;
                        stats[t].yellow += 1;
                        push(&mut events, inc.minute, t, EventKind::Yellow { player: id });
                    }
                    if inc.kind == 2 || second_yellow {
                        let l = line(side, id);
                        l.red = true;
                        l.rating -= 1.5;
                        mark_off(side, id, inc.minute);
                        stats[t].red += 1;
                        side.on_pitch.remove(k);
                        sent_off[t] += 1;
                        push(&mut events, inc.minute, t, EventKind::Red { player: id });
                    }
                }
                3 | 4 => {
                    if side.on_pitch.is_empty() {
                        continue;
                    }
                    let injured = inc.kind == 3;
                    let k = if injured {
                        rng.range_i64(0, side.on_pitch.len() as i64 - 1) as usize
                    } else {
                        // The bench's check on its tired players, by the same
                        // rules as a computer manager in the full engine: fresh
                        // legs come on when they are worth more than one of the
                        // three most tired players, a few minutes apart, and the
                        // last change is kept back until late on.
                        let minute = f32::from(inc.minute);
                        if tired_sub_at[t].is_some_and(|m| f32::from(inc.minute - m) < super::engine::AI_SUB_GAP()) {
                            continue;
                        }
                        if subs_used[t] + 1 >= super::engine::MAX_SUBS() && minute < super::engine::touchline::KEEP_ONE_UNTIL() {
                            continue;
                        }
                        let condition = |id: Id| side.lines.iter().find(|l| l.id == id).map_or(1.0, |l| l.condition_after);
                        let used: Vec<Id> = side.lines.iter().enumerate().filter(|&(i, _)| side.sub_on[i].is_some()).map(|(_, l)| l.id).collect();
                        let mut tired: Vec<usize> = (0..side.on_pitch.len()).filter(|&k| slot_of(side.sheet, side.on_pitch[k].0).position != GK).collect();
                        tired.sort_by(|&a, &b| condition(side.on_pitch[a].1.id).total_cmp(&condition(side.on_pitch[b].1.id)).then(a.cmp(&b)));
                        let worth = |k: usize| {
                            let (si, p) = side.on_pitch[k];
                            let pos = slot_of(side.sheet, si).position;
                            let ability = |q: &MatchPlayer| anchored_ability(q, pos) as f32 - if q.natural_position == pos { 0.0 } else { 5.0 };
                            let fresh = side
                                .sheet
                                .bench
                                .iter()
                                .filter(|q| !used.contains(&q.id) && q.natural_position != GK)
                                .max_by(|a, b| anchored_ability(a, pos).total_cmp(&anchored_ability(b, pos)));
                            fresh.is_some_and(|q| super::engine::fresh_legs_pay(ability(p), condition(p.id), ability(q), q.condition, minute))
                        };
                        match tired.into_iter().take(3).find(|&k| worth(k)) {
                            Some(k) => k,
                            None => continue,
                        }
                    };
                    let (si, off) = side.on_pitch[k];
                    if injured {
                        let days = injury_days(rng.f64());
                        line(side, off.id).injury_days = Some(days);
                        push(&mut events, inc.minute, t, EventKind::Injury { player: off.id });
                    }
                    if subs_used[t] >= super::engine::MAX_SUBS() {
                        if injured {
                            mark_off(side, off.id, inc.minute);
                            side.on_pitch.remove(k);
                        }
                        continue;
                    }
                    let pos = slot_of(side.sheet, si).position;
                    let used: Vec<Id> = side.lines.iter().enumerate().filter(|&(i, _)| side.sub_on[i].is_some()).map(|(_, l)| l.id).collect();
                    let pick = side
                        .sheet
                        .bench
                        .iter()
                        .filter(|p| !used.contains(&p.id) && (p.natural_position == GK) == (pos == GK))
                        .max_by(|a, b| anchored_ability(a, pos).total_cmp(&anchored_ability(b, pos)));
                    let Some(on) = pick else {
                        if injured {
                            mark_off(side, off.id, inc.minute);
                            side.on_pitch.remove(k);
                        }
                        continue;
                    };
                    subs_used[t] += 1;
                    if !injured {
                        tired_sub_at[t] = Some(inc.minute);
                    }
                    mark_off(side, off.id, inc.minute.max(1));
                    mark_on(side, on.id, inc.minute);
                    let fresh = side.lines.iter().position(|l| l.id == on.id).expect("bench player has a line");
                    rate[t][fresh] = drain_rate(on, pos, side.sheet, heat, luck(&mut rng));
                    side.on_pitch[k] = (si, on);
                    push(&mut events, inc.minute, t, EventKind::Substitution { off: off.id, on: on.id });
                }
                _ => {}
            }
        }
    }
    wear(&mut sides, &rate, clock, 90);
    // Stoppage time at the end of the second half.
    for (t, side) in sides.iter_mut().enumerate() {
        run_minutes(side, &rate[t], 3.0);
    }
    if !half_time_pushed {
        push(&mut events, 45, 2, EventKind::HalfTime);
    }

    let mut extra_time = false;
    let mut penalties = None;
    if cond.knockout && cond.tie_level(goals[0], goals[1]) {
        extra_time = true;
        push(&mut events, 90, 2, EventKind::ExtraTime);
        for side in sides.iter_mut() {
            recover(side);
        }
        let rates = expected(&strength_now(&sides[0]), &strength_now(&sides[1]));
        for (t, side) in sides.iter_mut().enumerate() {
            run_minutes(side, &rate[t], 30.0);
        }
        for t in 0..2 {
            let et_lambda = rates[t] / 3.2;
            xg[t] += et_lambda;
            for _ in 0..poisson(&mut rng, et_lambda) {
                let side = &mut sides[t];
                let weights: Vec<f64> = side.on_pitch.iter().map(|&(si, p)| scorer_weight(&slot_of(side.sheet, si), p)).collect();
                if weights.iter().sum::<f64>() <= 0.0 {
                    continue;
                }
                let scorer = side.on_pitch[rng.weighted_index(&weights)].1.id;
                let assist = if rng.chance(0.72) {
                    let aw: Vec<f64> = side
                        .on_pitch
                        .iter()
                        .map(|&(si, p)| {
                            if p.id == scorer {
                                0.0
                            } else {
                                let b = behaviour(side.sheet, si);
                                assist_weight(&slot_of(side.sheet, si), p) * f64::from(b.target.max(b.cross))
                            }
                        })
                        .collect();
                    if aw.iter().sum::<f64>() > 0.0 {
                        Some(side.on_pitch[rng.weighted_index(&aw)].1.id)
                    } else {
                        None
                    }
                } else {
                    None
                };
                goals[t] += 1;
                line(side, scorer).goals += 1;
                line(side, scorer).rating += 1.0;
                if let Some(a) = assist {
                    line(side, a).assists += 1;
                    line(side, a).rating += 0.6;
                }
                let minute = rng.range_i64(91, 120) as u16;
                let xgv = 0.1 + rng.f64() as f32 * 0.4;
                push(&mut events, minute, t, EventKind::Shot { player: scorer, on_target: true, xg: xgv });
                push(&mut events, minute, t, EventKind::Goal { scorer, assist, penalty: false, own_goal: false });
            }
        }
        if cond.tie_level(goals[0], goals[1]) {
            let (mut h, mut a) = (0u8, 0u8);
            for round in 0..30 {
                if rng.chance(0.76) {
                    h += 1;
                }
                if rng.chance(0.76) {
                    a += 1;
                }
                if round >= 4 && h != a {
                    break;
                }
            }
            if h == a {
                h += 1;
            }
            penalties = Some((h, a));
            push(&mut events, 120, 2, EventKind::Penalties { home: h, away: a });
        }
    }
    let end_minute: u16 = if extra_time { 120 } else { 90 };
    push(&mut events, end_minute, 2, EventKind::FullTime);
    add_stoppage(&mut events, cond.seed, extra_time);

    // Team stats from expected goals and strength.
    let mid_share = 0.5 + ((kickoff[0].midfield - kickoff[1].midfield) * 0.012).clamp(-0.15, 0.15) + (if cond.home_advantage { 0.02 } else { 0.0 });
    let home_poss = (mid_share * 100.0).round() as f32;
    for t in 0..2 {
        let share = if t == 0 { mid_share } else { 1.0 - mid_share };
        let s = &mut stats[t];
        s.possession = if t == 0 { home_poss } else { 100.0 - home_poss };
        s.xg = ((xg[t] * (0.8 + 0.4 * rng.f64())) * 100.0).round() as f32 / 100.0;
        s.shots = (xg[t] * 8.5 + rng.normal(0.0, 2.0)).max(f64::from(goals[t])).round() as u16;
        s.on_target = ((f64::from(s.shots) * 0.36).round() as u16).max(u16::from(goals[t])).min(s.shots);
        s.passes = (share * 900.0 + rng.normal(0.0, 40.0)).max(150.0) as u16;
        s.passes_completed = (f64::from(s.passes) * (0.68 + 0.14 * share)) as u16;
        s.tackles = (16.0 + rng.normal(0.0, 4.0)).max(4.0) as u16;
        s.fouls = (11.0 + rng.normal(0.0, 3.0)).max(3.0) as u16;
        s.corners = (xg[t] * 3.2 + rng.normal(0.0, 1.5)).max(0.0).round() as u16;
    }

    // Finalise player lines: minutes, ratings, condition.
    let mut players = Vec::new();
    for (t, side) in sides.iter_mut().enumerate() {
        let (gf, ga) = (goals[t], goals[1 - t]);
        let result_bonus = match gf.cmp(&ga) {
            std::cmp::Ordering::Greater => 0.3,
            std::cmp::Ordering::Less => -0.3,
            std::cmp::Ordering::Equal => 0.0,
        };
        let starters: Vec<(Id, Position)> = side.sheet.starters.iter().zip(&side.sheet.slots).map(|(p, s)| (p.id, s.position)).collect();
        let all: Vec<&MatchPlayer> = side.sheet.starters.iter().chain(&side.sheet.bench).collect();
        for (idx, l) in side.lines.iter_mut().enumerate() {
            let starter = starters.iter().find(|(id, _)| *id == l.id);
            let minutes = match side.sub_on[idx] {
                Some(on) => side.sub_off[idx].unwrap_or(end_minute).saturating_sub(on).max(1),
                None => 0,
            };
            l.minutes = minutes;
            if minutes == 0 {
                continue;
            }
            let p = all.iter().find(|p| p.id == l.id).unwrap();
            let pos = starter.map(|s| s.1).unwrap_or(p.natural_position);
            let mut rating = l.rating + result_bonus + rng.normal(0.0, 0.45) as f32;
            if ga == 0 && matches!(pos, GK | CB | LB | RB) {
                rating += 0.4;
            }
            if pos == GK {
                rating -= 0.15 * f32::from(ga);
            }
            l.rating = (rating.clamp(3.0, 10.0) * 10.0).round() / 10.0;
            players.push(l.clone());
        }
    }

    MatchOutcome {
        home_goals: goals[0],
        away_goals: goals[1],
        extra_time,
        penalties,
        events,
        stats,
        players,
        replay: None,
        analysis: None,
        pds: Vec::new(),
        notes: Vec::new(),
        sub_clashes: Vec::new(),
    }
}

/// How much more or less than usual a game asks of one player.
fn luck(rng: &mut Rng) -> f32 {
    (1.0 + rng.normal(0.0, 0.06) as f32).clamp(0.85, 1.15)
}

/// A side's strength from the players on the pitch now, as tired as they are.
fn strength_now(side: &Side) -> Strength {
    strength(side.on_pitch.iter().map(|&(si, p)| {
        let fitness = side.lines.iter().find(|l| l.id == p.id).map_or(p.condition, |l| l.condition_after);
        (slot_of(side.sheet, si), p, fitness)
    }))
}

/// Wears the players on the pitch down by `minutes` of work.
fn run_minutes(side: &mut Side, rate: &[f32], minutes: f32) {
    for &(_, p) in &side.on_pitch {
        if let Some(k) = side.lines.iter().position(|l| l.id == p.id) {
            let l = &mut side.lines[k];
            l.condition_after = (l.condition_after - rate[k] * minutes).max(super::engine::MIN_ENERGY());
        }
    }
}

/// The break before the second half or extra time gives a little back.
fn recover(side: &mut Side) {
    for &(_, p) in &side.on_pitch {
        if let Some(l) = side.lines.iter_mut().find(|l| l.id == p.id) {
            l.condition_after = (l.condition_after + super::engine::BREAK_RECOVERY()).min(1.0);
        }
    }
}

/// Plays the minutes after `from` up to `to` for both sides. Going past
/// 45 adds the first half's stoppage time and the half-time break.
fn wear(sides: &mut [Side; 2], rate: &[Vec<f32>; 2], from: u16, to: u16) {
    if to <= from {
        return;
    }
    for (t, side) in sides.iter_mut().enumerate() {
        if from <= 45 && to > 45 {
            run_minutes(side, &rate[t], f32::from(45 - from) + 2.0);
            recover(side);
            run_minutes(side, &rate[t], f32::from(to - 45));
        } else {
            run_minutes(side, &rate[t], f32::from(to - from));
        }
    }
}

fn slot_of(sheet: &TeamSheet, index: usize) -> Slot {
    sheet.slots.get(index).copied().unwrap_or(Slot { position: CM, x: 0.4, y: 0.5 })
}

fn line<'a>(side: &'a mut Side, id: Id) -> &'a mut PlayerMatchStats {
    side.lines.iter_mut().find(|l| l.id == id).expect("player in match")
}

fn mark_on(side: &mut Side, id: Id, minute: u16) {
    if let Some(i) = side.lines.iter().position(|l| l.id == id) {
        side.sub_on[i] = Some(minute);
    }
}

fn mark_off(side: &mut Side, id: Id, minute: u16) {
    if let Some(i) = side.lines.iter().position(|l| l.id == id) {
        side.sub_off[i] = Some(minute);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Attributes, Id};
    use crate::tactics::*;

    fn sheet(id: Id) -> TeamSheet {
        let slots = formation_slots("4-4-2");
        let starters = slots
            .iter()
            .enumerate()
            .map(|(i, s)| MatchPlayer {
                id: id * 100 + i as Id,
                name: format!("P{i}"),
                number: i as u8 + 1,
                natural_position: s.position,
                ability: 0,
                attributes: Attributes::from_values(&vec![60; Attributes::NAMES.len()]),
                condition: 1.0,
                injury_proneness: 30,
                height_cm: 182,
                left_foot: 40,
                right_foot: 80,
                discipline: 0,
                traits: Vec::new(),
                pds: Default::default(),
                sub_reluctant: false,
                imprints: Vec::new(),
            })
            .collect();
        TeamSheet { club_id: id, formation: "4-4-2".into(), slots, starters, ..TeamSheet::default() }
    }

    /// Every detailed instruction, player instruction, plan and set-piece
    /// setting moves the quick model's expectation too, so matches the
    /// player does not watch feel the same tactics.
    #[test]
    fn every_new_setting_reaches_the_quick_model() {
        let (base_a, b) = (sheet(1), sheet(2));
        let base = tactical(&base_a, &b);
        let check = |name: &str, f: &dyn Fn(&mut TeamSheet)| {
            let mut a = base_a.clone();
            f(&mut a);
            assert_ne!(tactical(&a, &b), base, "{name} changed nothing in the quick model");
        };
        let adv = |name: &str, f: &dyn Fn(&mut Advanced)| check(name, &|s| f(&mut s.instructions.advanced));
        adv("switch play", &|a| a.switch_play = Amount::More);
        adv("half-spaces", &|a| a.half_spaces = true);
        adv("third man", &|a| a.third_man_runs = true);
        adv("overload", &|a| a.overload = Overload::Left);
        adv("cutbacks", &|a| a.cutbacks = true);
        adv("late runs", &|a| a.late_runs = true);
        adv("box presence", &|a| a.box_presence = Amount::More);
        adv("play for set pieces", &|a| a.play_for_set_pieces = true);
        adv("keeper in build-up", &|a| a.keeper_in_build_up = true);
        adv("compact", &|a| a.compactness = 1);
        adv("vertical", &|a| a.vertical_compactness = 1);
        adv("defensive width", &|a| a.defensive_width = 1);
        adv("rest defence", &|a| a.rest_defence = 5);
        adv("press zone", &|a| a.press_zone = PressZone::Wide);
        adv("trigger", &|a| a.trigger_back_pass = true);
        adv("man marking", &|a| a.marking = MarkingScheme::Man);
        adv("double wide", &|a| a.double_wide = true);
        adv("track runners", &|a| a.track_runners = true);
        adv("defend the box", &|a| a.defend_zone = DefendZone::Box);
        adv("in your own box", &|a| a.own_box = OwnBox::Clear);
        adv("painted press zones", &|a| a.painted.press = vec![4, 5, 10, 11]);
        adv("painted protect zones", &|a| a.painted.protect = vec![0, 1, 24, 25]);
        {
            // Phase setups reach the quick model through the blended
            // instructions (mentality is read by the main expectation).
            let mut a = base_a.clone();
            a.instructions.phases.final_third.mentality = Some(90);
            assert!(blended(&a).unwrap().instructions.mentality > a.instructions.mentality, "phase setups changed nothing in the quick model");
        }
        check("quick throws", &|s| s.instructions.distribution = Distribution::QuickThrow);
        check("long to the target man", &|s| s.instructions.distribution = Distribution::TargetMan);
        check("drawn run", &|s| {
            s.plans = s.slots.iter().map(|sl| SlotPlan::default_for(sl.position)).collect();
            s.plans[10].instructions.run = Some(crate::tactics::CustomRun { x: 0.9, y: 0.3, when: Default::default() });
        });
        check("custom role", &|s| {
            s.plans = s.slots.iter().map(|sl| SlotPlan::default_for(sl.position)).collect();
            let base = s.plans[10].role;
            s.plans[10].custom = Some(crate::tactics::CustomRole {
                id: "c".into(),
                name: "Mine".into(),
                base,
                tweaks: crate::tactics::RoleTweaks { runs: 2, ..Default::default() },
                note: String::new(),
                legend: None,
            });
        });
        check("drop midfielder", &|s| {
            s.instructions.advanced.drop_midfielder = true;
        });
        check("player instructions", &|s| {
            s.plans = s
                .slots
                .iter()
                .map(|sl| {
                    let mut p = SlotPlan::default_for(sl.position);
                    p.instructions.through_balls = 1;
                    p
                })
                .collect()
        });
        check("match plan", &|s| s.match_plan.rules = MatchPlan::templates());
        adv("sideways trigger", &|a| a.trigger_sideways = true);
        adv("full-back trigger", &|a| a.trigger_full_back = true);
        adv("partnership", &|a| a.partnerships = vec![crate::tactics::Partnership { a: 9, b: 10, kind: crate::tactics::PartnerKind::DropAndRun }]);
        for role in [crate::tactics::Role::Regista, crate::tactics::Role::Mezzala, crate::tactics::Role::Libero] {
            check(role.info().name, &|s| {
                s.plans = s.slots.iter().map(|sl| if role.fits(sl.position) { SlotPlan::new(role, None) } else { SlotPlan::default_for(sl.position) }).collect()
            });
        }
        check("drill", &|s| s.drill.pressing = 0.2);
        check("routines", &|s| {
            s.set_pieces.routines = vec![setpieces::template(RoutineKind::Corner, Delivery::NearPost)];
            s.set_pieces.corner_left = Some(0);
        });
        check("marking jobs", &|s| s.set_pieces.assignments = vec![MarkJob { slot: 2, player: 209 }]);
    }

    fn sheet_with_bench(id: Id) -> TeamSheet {
        let mut s = sheet(id);
        s.bench = s
            .starters
            .iter()
            .take(7)
            .enumerate()
            .map(|(i, p)| {
                let mut b = p.clone();
                b.id = id * 100 + 50 + i as Id;
                b.name = format!("B{i}");
                b.number = 12 + i as u8;
                b
            })
            .collect();
        s
    }

    #[test]
    fn departed_subs_remain_in_outcome_and_possession_sums_to_100() {
        let (home, away) = (sheet_with_bench(1), sheet_with_bench(2));
        let mut saw_departed_sub = false;
        let mut saw_et_goal = false;
        for seed in 1u64..=400 {
            let cond = MatchConditions {
                pitch_length: 105.0,
                pitch_width: 68.0,
                weather: Weather::Clear,
                home_advantage: true,
                referee_strictness: 95,
                referee: Default::default(),
                pitch: 20,
                temperature: 14,
                knockout: seed % 4 == 0,
                seed: seed * 7919 + 1,
                aggregate: [0, 0],
            };
            let o = simulate(&home, &away, &cond);
            assert_eq!(o.stats[0].possession + o.stats[1].possession, 100.0, "seed {seed} possession mismatch");
            let mut subbed_on: Vec<Id> = Vec::new();
            let mut departed: Vec<Id> = Vec::new();
            for e in &o.events {
                match e.kind {
                    EventKind::Substitution { off, on } => {
                        subbed_on.push(on);
                        if subbed_on.contains(&off) {
                            departed.push(off);
                        }
                    }
                    EventKind::Red { player } => {
                        if subbed_on.contains(&player) {
                            departed.push(player);
                        }
                    }
                    EventKind::Injury { player } => {
                        if subbed_on.contains(&player) {
                            departed.push(player);
                        }
                    }
                    EventKind::Goal { scorer, .. } if e.minute > 90 => {
                        saw_et_goal = true;
                        assert!(
                            o.events.iter().any(|se| se.minute == e.minute && matches!(se.kind, EventKind::Shot { player, on_target: true, .. } if player == scorer)),
                            "seed {seed} ET goal at {} missing Shot event",
                            e.minute
                        );
                    }
                    _ => {}
                }
            }
            for id in &subbed_on {
                let l = o.players.iter().find(|p| p.id == *id);
                assert!(l.is_some_and(|p| p.minutes > 0), "seed {seed} sub {id} missing from outcome.players");
            }
            if !departed.is_empty() {
                saw_departed_sub = true;
            }
        }
        assert!(saw_departed_sub, "expected at least one sub to depart across 400 seeds");
        assert!(saw_et_goal, "expected at least one ET goal across 400 seeds");
    }
}

/// Gives a quick-simmed match its added time. The last 15 minutes of each
/// half are stretched over 15 + added minutes, so late goals can land in
/// stoppage time ("90+3") as they do in the full engine. A separate random
/// stream is used so the result of the match never changes.
fn add_stoppage(events: &mut [MatchEvent], seed: u64, extra_time: bool) {
    let mut rng = Rng::new(seed ^ 0x5d0f_a11e_d7a9_e000);
    let first = rng.range_u32(1, 4) as u16;
    let second = rng.range_u32(3, 7) as u16;
    for e in events.iter_mut() {
        let structural = matches!(e.kind, EventKind::Kickoff | EventKind::HalfTime | EventKind::FullTime | EventKind::ExtraTime | EventKind::Penalties { .. });
        if structural {
            match e.kind {
                EventKind::HalfTime => e.stoppage = first,
                EventKind::ExtraTime => e.stoppage = second,
                EventKind::FullTime if !extra_time => e.stoppage = second,
                _ => {}
            }
            continue;
        }
        for (from, end, added) in [(31u16, 45u16, first), (76, 90, second)] {
            if e.minute >= from && e.minute <= end && e.stoppage == 0 {
                let stretched = from + ((e.minute - from) as u32 * (15 + added) as u32 / 15) as u16;
                if stretched > end {
                    e.minute = end;
                    e.stoppage = stretched - end;
                } else {
                    e.minute = stretched;
                }
            }
        }
    }
    events.sort_by_key(|e| {
        let last = matches!(e.kind, EventKind::HalfTime | EventKind::FullTime | EventKind::ExtraTime | EventKind::Penalties { .. });
        (e.minute, e.stoppage, last)
    });
}
