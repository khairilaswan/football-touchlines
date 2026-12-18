//! Cohesive team positioning, phase-aware build-up/rest-defence,
//! attribute-weighted line discipline, and emergent off-ball pocket finding.
//!
//! Design principle: every adjustment reflects what a real footballer reads
//! and wants — scaled by his attributes, role, and team tactics — with no
//! rigid glass walls, magnetic force fields, or choreographed stencils.

use super::*;

crate::knobs! {
    POSITIONING in "engine.positioning", group "match", section "Off-ball positioning";
    /// Base vertical gap (metres) between the defending back line and midfield line in open play.
    pub(super) LINE_GAP_OPEN: f32 = 10.5;
    /// Vertical gap (metres) between back line and midfield line when defending around the box,
    /// keeping midfielders guarding the edge of the box / cutback lane instead of the 6-yard line.
    pub(super) LINE_GAP_BOX: f32 = 7.5;
    /// Maximum vertical stretch (metres) of a settled defending block from back line to front line.
    pub(super) BLOCK_MAX_DEPTH: f32 = 34.0;
    /// Minimum lateral separation (metres) between CBs when pinching into final-third rest defence.
    pub(super) REST_CB_HALF_Y: f32 = 0.11;
    /// Maximum local pocket-finding search radius (metres) for high off-ball / roaming attackers.
    pub(super) POCKET_RADIUS_MAX: f32 = 6.5;
    /// Hysteresis bonus for staying committed to a previously chosen attacking pocket.
    pub(super) POCKET_STICK: f32 = 0.14;
    /// Soft preferred distance (metres) from teammates when choosing an attacking off-ball pocket.
    pub(super) POCKET_TEAMMATE_GAP: f32 = 6.5;
}

/// Smooth Hermite interpolation between `edge0` and `edge1` (0..=1).
#[inline]
pub(super) fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    if (edge1 - edge0).abs() < 1e-5 {
        return if x >= edge1 { 1.0 } else { 0.0 };
    }
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Shared tactical picture for one team at the current instant.
/// Computed purely from the pitch state so `shape_target` stays deterministic
/// and mirror-symmetric whether called from `plan_moves` or unit tests.
#[derive(Clone, Copy, Debug)]
pub(super) struct TeamFrame {
    /// Smooth 0..1 weight for Phase 1 deep build-up (1 below 0.28, 0 above 0.45).
    pub(super) build_w: f32,
    /// Smooth 0..1 weight for Phase 3 final-third play (0 below 0.58, 1 above 0.74).
    pub(super) final_w: f32,
    /// Ball reference point in this team's own frame (0 = own goal/left, 1 = opp goal/right).
    pub(super) ball_frac: f32,
    pub(super) ball_yfrac: f32,
    /// Shared defending back-line x-fraction (team frame, 0..1).
    pub(super) back_line_x: f32,
    /// Shared defending midfield-line floor x-fraction (team frame, 0..1).
    pub(super) mid_line_x: f32,
    /// Shared defending front-line ceiling x-fraction (team frame, 0..1).
    pub(super) front_line_x: f32,
    /// Average CB x-fraction currently on pitch (team frame, 0..1).
    pub(super) cb_avg_x: f32,
    /// Expected GK build-up x-fraction (team frame, 0..1).
    pub(super) gk_build_x: f32,
    /// True when the keeper is actively stepping out into build-up.
    pub(super) gk_building: bool,
}

impl Engine {
    /// Computes the shared tactical frame for `team` (either in possession or defending).
    pub(super) fn team_frame(&self, team: usize, in_possession: bool) -> TeamFrame {
        let l = self.length().max(1.0);
        let instr = self.instr(team);
        let adv = &instr.advanced;
        let play = if in_possession { self.ref_point() } else { self.def_ref(team) };
        let ball_frac = self.to_frac(team, play.0);
        let ball_yfrac = self.y_frac(team, play.1);

        let build_w = smoothstep(0.45, 0.28, ball_frac);
        let final_w = smoothstep(0.58, 0.74, ball_frac);

        // Average on-pitch CB depth (falls back to typical 0.20 if no CB on pitch).
        let (cb_sum, cb_n) = self
            .on_pitch(team)
            .into_iter()
            .filter(|&j| self.agents[j].slot.position == CB)
            .fold((0.0f32, 0u32), |(s, n), j| (s + self.to_frac(team, self.agents[j].x), n + 1));
        let cb_avg_x = if cb_n > 0 { cb_sum / cb_n as f32 } else { 0.20 };

        // Average CB out-of-possession slot x for cohesive defensive line reference.
        let (slot_sum, slot_n) = self
            .on_pitch(team)
            .into_iter()
            .filter(|&j| self.agents[j].slot.position == CB)
            .fold((0.0f32, 0u32), |(s, n), j| (s + self.agents[j].oop_slot.x, n + 1));
        let cb_slot_x = if slot_n > 0 { slot_sum / slot_n as f32 } else { 0.195 };

        // Keeper's build-up depth in team frame.
        let gk_sweep = self.keeper(team).map(|k| self.beh(k).sweep.max(0.0)).unwrap_or(0.0);
        let gk_building = adv.keeper_in_build_up && ball_frac < 0.42;
        let gk_out_m = if gk_building {
            10.5
        } else {
            (4.0 + 7.5 * ball_frac + 5.0 * gk_sweep).clamp(2.5, 16.5)
        };
        let gk_build_x = (gk_out_m / l).clamp(0.02, 0.20);

        // Shared defensive back-line depth (team frame).
        let line = f32::from(instr.line_height) / 100.0;
        let sx = if adv.vertical_compactness != 0 {
            0.32 + (cb_slot_x - 0.32) * (1.0 - 0.1 * f32::from(adv.vertical_compactness))
        } else {
            cb_slot_x
        };
        let mut back_x = sx * 0.9 + (ball_frac - 0.5) * 0.45 + 0.06 + 0.10 * (line - 0.5);
        if instr.engagement != 50 {
            back_x += 0.12 * (f32::from(instr.engagement) / 100.0 - 0.5);
        }
        match instr.line_behaviour {
            LineBehaviour::StepUp if ball_frac > 0.35 => back_x += 0.025,
            LineBehaviour::DropOff if ball_frac > 0.30 => back_x -= 0.03,
            _ => {}
        }
        let shift = self.line_shift(team);
        back_x = if shift < 0.0 {
            (back_x + shift).max(back_x.min(0.10))
        } else {
            (back_x + shift).min((ball_frac - 4.0 / l).max(back_x))
        };
        if instr.on_loss == OnLoss::Regroup && self.just_lost(team) {
            back_x -= 0.04;
        }
        if adv.defend_zone == DefendZone::Box && ball_frac < 0.50 {
            back_x -= 0.015;
        }
        let hold = self.hold_line(ball_frac);
        back_x = back_x.min((ball_frac - 0.045).max(0.05)).max(hold).clamp(0.05, 0.62);

        // Shared midfield-line floor: stays cleanly ahead of the back line so midfielders
        // guard the edge of the box / cutback zone (~14–20m) instead of collapsing onto CBs.
        let deep_t = smoothstep(0.42, 0.18, ball_frac);
        let mut gap_m = LINE_GAP_OPEN() + (LINE_GAP_BOX() - LINE_GAP_OPEN()) * deep_t;
        if adv.vertical_compactness != 0 {
            gap_m = (gap_m - 1.8 * f32::from(adv.vertical_compactness)).clamp(5.5, 14.5);
        }
        let mid_line_x = (back_x + gap_m / l).min(0.84);

        // Cohesive defensive block ceiling (prevents 60m vertical scatter in settled defending).
        let mut block_m = BLOCK_MAX_DEPTH() - 4.0 * f32::from(adv.vertical_compactness);
        // High-engagement/pressing sides naturally stretch a little more to press upfield.
        let engage = f32::from(instr.engagement) / 100.0;
        block_m += 8.0 * (engage - 0.5);
        let front_line_x = (back_x + block_m.clamp(22.0, 44.0) / l).clamp(mid_line_x + 0.08, 0.92);

        TeamFrame {
            build_w,
            final_w,
            ball_frac,
            ball_yfrac,
            back_line_x: back_x,
            mid_line_x,
            front_line_x,
            cb_avg_x,
            gk_build_x,
            gk_building,
        }
    }

    /// Safe build-up depth (team frame x-fraction) for a midfielder dropping
    /// toward the centre-backs (`drop_midfielder` or `DropBetweenCentreBacks`).
    ///
    /// - When the keeper joins build-up (`keeper_in_build_up`), the GK already
    ///   acts as the central build-up vertex (~10.5m), so the dropping pivot
    ///   sits in the pocket just ahead of the CBs and penalty arc rather than
    ///   colliding with his own keeper.
    /// - Otherwise, he slots cleanly between the CBs at their average depth
    ///   (never behind them inside the 6-yard box).
    pub(super) fn drop_pivot_coords(&self, _team: usize, frame: &TeamFrame) -> (f32, f32) {
        let l = self.length().max(1.0);
        if frame.gk_building {
            // GK already splits the CBs centrally; pivot takes the pocket ahead of the box.
            let x = frame
                .cb_avg_x
                .max(frame.gk_build_x + 8.5 / l)
                .max(0.19)
                .min(0.32);
            // Angle slightly ball-side to open a clean diagonal lane past the first press.
            let y = (0.5 + (frame.ball_yfrac - 0.5) * 0.22).clamp(0.34, 0.66);
            (x, y)
        } else {
            // Genuine drop between the split CBs — always outside the 6-yard box and
            // well clear of the goalkeeper.
            let x = frame
                .cb_avg_x
                .max(frame.gk_build_x + 7.5 / l)
                .max(0.16)
                .min(0.28);
            let y = (0.5 + (frame.ball_yfrac - 0.5) * 0.12).clamp(0.40, 0.60);
            (x, y)
        }
    }

    /// Attribute-weighted back-line depth floor when a defender (`CB | LB | RB`)
    /// is marking an opponent off the ball.
    ///
    /// Replaces the old 14m `hold_line` cap (which let one CB drop 15m behind
    /// his partners when the ball was 80m away). Good positioning + concentration
    /// keeps the defender aligned with the team's `back_line_x` when there is no
    /// live ball-in-behind threat; poor readers can still sag a few yards deeper.
    pub(super) fn mark_line_floor(&self, i: usize, o: usize) -> f32 {
        let team = self.agents[i].team;
        let l = self.length().max(1.0);
        let frame = self.team_frame(team, false);
        let box_floor = self.hold_line(frame.ball_frac).min((frame.ball_frac - 0.045).max(0.05));

        // If the ball is already in/near our defending third, or a live ball has
        // been played free (e.g. through ball / cross), drop all the way to the
        // box floor to track runners rather than playing an artificial trap.
        if frame.ball_frac < 0.36 || self.ball == Ball::Free {
            return (box_floor - 0.5 / l).max(0.04);
        }

        // Check if the attacker is actively sprinting toward our goal while the
        // ball carrier has time/space to play a ball in behind right now.
        let oa = &self.agents[o];
        let attack_towards_us = if team == 0 { -oa.vx } else { oa.vx };
        let live_in_behind = match self.ball {
            Ball::Held(c) if self.agents[c].team != team => {
                let carrier_free = self.pressure(c, 4.0) < 0.35;
                let within_pass_range = dist(self.pos(c), self.pos(o)) < 48.0;
                attack_towards_us > 4.2 && carrier_free && within_pass_range
            }
            _ => false,
        };
        if live_in_behind {
            return (box_floor - 0.5 / l).max(0.04);
        }

        // Settled play further upfield: read the team's shared back line.
        // High positioning + concentration holds within ~1.5m; poor readers may sag ~5m.
        let read = 0.5 * self.attr(i, |a| a.positioning) + 0.5 * self.attr(i, |a| a.concentration);
        let sag_m = (5.5 - 4.0 * read).clamp(1.2, 6.0);
        let line_floor = (frame.back_line_x - sag_m / l).max(box_floor);
        line_floor.max(0.05)
    }

    /// Zone-anchored target for a `loose` mark (opponent outside `MARK_ZONE`).
    ///
    /// Honors the football reality of zonal / mixed defending: far from goal,
    /// a defender shadows his man *from his tactical shape* rather than abandoning
    /// his lane completely, tightening smoothly to full man-marking as the
    /// opponent approaches `MARK_ZONE` (27m from goal). Explicit `Man` marking
    /// remains tight everywhere.
    pub(super) fn loose_mark_target(
        &self,
        i: usize,
        o: usize,
        gap: f32,
        cap: Option<f32>,
    ) -> (f32, f32) {
        let team = self.agents[i].team;
        let shape = self.shape_target(i, false);
        let mark = self.mark_spot(i, o, gap, cap);
        let adv = &self.instr(team).advanced;
        let own_goal = self.goal_centre(1 - team);
        let d_goal = dist(self.pos(o), own_goal);

        // Under Man marking, stay genuinely tight on the man everywhere.
        let mut weight = match adv.marking {
            MarkingScheme::Man => 0.90,
            MarkingScheme::Zonal => {
                // Smoothly tighten from 0.30 (far upfield) -> 0.92 (edge of MARK_ZONE).
                let near = smoothstep(MARK_ZONE() + 34.0, MARK_ZONE(), d_goal);
                0.30 + 0.62 * near
            }
            MarkingScheme::Mixed => {
                let back = matches!(self.agents[i].slot.position, CB | LB | RB);
                let near = smoothstep(MARK_ZONE() + 34.0, MARK_ZONE(), d_goal);
                if back {
                    0.32 + 0.60 * near
                } else {
                    0.48 + 0.46 * near
                }
            }
        };

        // Tight-marking instruction or opposition tight-marking order pulls tighter.
        if self.beh(i).mark_tight || self.instr(team).tight_marking || self.opp_order(o).is_some_and(|x| x.tight) {
            weight = (weight + 0.16).min(0.96);
        }

        // Tactical discipline: well-drilled, high-positioning defenders balance shape
        // and shadow cleanly; undisciplined ones get pulled a little closer to the man.
        let drill = self.sheets[team].drill.out_of_possession;
        let pos_attr = self.attr(i, |a| a.positioning);
        let disc = (0.5 * drill + 0.5 * pos_attr).clamp(0.0, 1.0);
        if adv.marking != MarkingScheme::Man {
            weight = (weight + 0.12 * (0.5 - disc)).clamp(0.24, 0.96);
        }

        let mut blended = (shape.0 + (mark.0 - shape.0) * weight, shape.1 + (mark.1 - shape.1) * weight);

        // Keep back-line markers disciplined relative to their shared line floor.
        if matches!(self.agents[i].slot.position, CB | LB | RB) {
            let floor = self.mark_line_floor(i, o);
            if self.to_frac(team, blended.0) < floor {
                blended.0 = self.to_x(team, floor);
            }
        }
        blended
    }

    /// True when play is in an unsettled 50/50 scramble (deflections, loose balls,
    /// or rapid possession ping-pong) where neither side has clean control.
    pub(super) fn is_contested(&self) -> bool {
        if self.ball != Ball::Free || self.shot.is_some() || self.dead_ball {
            return false;
        }
        let since_kick = self.clock - self.kick.at;
        let loose_touch = self.kick.kind == KickKind::Touch && since_kick > 0.12;
        let stray_ball = (self.kick.settled || self.kick.to.is_none()) && since_kick > 0.35;
        let ping_pong = self.clock < self.contested_until;
        loose_touch || stray_ball || ping_pong
    }

    /// Target for an off-ball outfield player during a contested loose-ball scramble:
    /// blends toward a compact protective / second-ball posture rather than whiplash-
    /// flipping between full attacking spread and full defending shape.
    pub(super) fn contested_target(&self, i: usize, defending: bool) -> (f32, f32) {
        let def_t = self.shape_target(i, false);
        let att_t = self.shape_target(i, true);
        // Bias slightly more defensive so back lines stay secure while midfielders
        // stay ready to attack if they win the second ball.
        let att_w = if defending { 0.25 } else { 0.42 };
        let mut t = (def_t.0 + (att_t.0 - def_t.0) * att_w, def_t.1 + (att_t.1 - def_t.1) * att_w);

        // Midfielders close to a loose ball step naturally toward a ~8.5m goal-side
        // second-ball ring so they are ready to collect rebounds without piling onto chasers.
        if matches!(self.agents[i].slot.position, DM | CM | AM) {
            let bp = self.ball_pos();
            let d = dist(self.pos(i), bp);
            if (8.0..20.0).contains(&d) {
                let own = self.goal_centre(1 - self.agents[i].team);
                let bd = dist(bp, own).max(0.1);
                let ring = (
                    (bp.0 + (own.0 - bp.0) / bd * 8.5).clamp(2.0, self.length() - 2.0),
                    (bp.1 + (own.1 - bp.1) / bd * 8.5).clamp(2.0, self.width() - 2.0),
                );
                t = (t.0 + (ring.0 - t.0) * 0.35, t.1 + (ring.1 - t.1) * 0.35);
            }
        }
        t
    }

    /// Attribute-driven local pocket finding for an attacking off-ball outfielder.
    ///
    /// Replaces artificial `sin(clock)` roaming and rigid box stencils: the player
    /// evaluates a mirror-symmetric 9-point local stencil around his tactical anchor
    /// (plus his previously committed pocket for human decision hysteresis), seeking:
    /// - open space away from defenders,
    /// - a clear passing lane from the ball carrier (out of cover shadows),
    /// - distinct lanes from attacking teammates (decision-level spacing, not magnets),
    /// - dangerous box / delivery angles when the ball is in the final third.
    ///
    /// Returns `(chosen_target, found_clear_pocket)`.
    pub(super) fn find_attacking_pocket(
        &self,
        i: usize,
        anchor: (f32, f32),
        carrier: Option<usize>,
        already_planned: &[(usize, (f32, f32), f32)],
    ) -> ((f32, f32), bool) {
        let a = &self.agents[i];
        let team = a.team;
        let pos = a.slot.position;
        if pos == GK {
            return (anchor, false);
        }

        let b = self.beh(i);
        let instr = self.instr(team);
        let adv = &instr.advanced;
        let off_ball = self.attr(i, |x| x.off_ball).clamp(0.1, 1.25);
        let anticipation = self.attr(i, |x| x.anticipation).clamp(0.1, 1.25);
        let teamwork = self.attr(i, |x| x.teamwork).clamp(0.1, 1.25);
        let free = self.freedom(i);
        let creative = (f32::from(instr.creative_freedom) / 100.0 - 0.5) * 2.0; // -1..+1

        // Search radius: disciplined / stay-back / CB roles search tightly;
        // high off_ball / roaming / creative / undisciplined attackers explore wider pockets.
        let hold_back = b.stay_back || (adv.rest_defence > 0 && self.in_rest_defence(i, adv.rest_defence));
        let disc = self.discipline(i);
        let disc_roam = if disc < 0.45 && pos != CB { 1.4 * (0.45 - disc) / 0.45 } else { 0.0 };
        let mut radius = if pos == CB || hold_back {
            1.6 + 1.4 * off_ball
        } else {
            2.2 + 3.0 * off_ball + 1.4 * (b.roam / 0.08).clamp(0.0, 1.2) + 0.8 * creative + disc_roam
        };
        if free > 1.0 {
            radius *= 1.0 + 0.25 * (free - 1.0);
        } else if free < 1.0 {
            radius *= 0.65 + 0.35 * free;
        }
        let dwell = self.zone_dwell();
        if dwell > 2.5 && pos != CB && !hold_back {
            // When build-up stalls in one zone, attackers with good off-ball
            // movement explore slightly wider angles to break the stalemate.
            let stall = ((dwell - 2.5) / 4.0).clamp(0.0, 1.0);
            radius += 1.4 * off_ball * stall;
        }
        radius = radius.clamp(1.5, POCKET_RADIUS_MAX() + 1.0);

        let (l, w) = (self.length(), self.width());
        let onside = self.offside_line(team).max(self.to_frac(team, self.ref_point().0));
        let behind = if matches!(pos, ST | LW | RW) { 0.01 } else { 0.04 };
        let max_fx = (onside - behind).clamp(0.08, 0.97);

        let clamp_spot = |p: (f32, f32)| -> (f32, f32) {
            let mut fx = self.to_frac(team, p.0).clamp(0.05, max_fx);
            let mut fy = self.y_frac(team, p.1).clamp(0.04, 0.96);
            if let Some(z) = b.zone {
                fx = fx.clamp(z.x0, z.x1);
                fy = fy.clamp(z.y0, z.y1);
            }
            (self.to_x(team, fx).clamp(2.0, l - 2.0), self.y_for(team, fy).clamp(2.0, w - 2.0))
        };

        // Gather opponents (excluding GK) and teammate spots (prefer already-planned
        // targets so two teammates don't pick the same lane on the same tick).
        let mut opps: [(f32, f32); 11] = [(0.0, 0.0); 11];
        let mut n_opps = 0usize;
        for o in self.on_pitch(1 - team) {
            if self.agents[o].slot.position != GK && n_opps < opps.len() {
                opps[n_opps] = self.pos(o);
                n_opps += 1;
            }
        }
        let mut mates: [(f32, f32); 11] = [(0.0, 0.0); 11];
        let mut n_mates = 0usize;
        for m in self.on_pitch(team) {
            if m == i || Some(m) == carrier || n_mates >= mates.len() {
                continue;
            }
            let mp = already_planned
                .iter()
                .find(|x| x.0 == m)
                .map(|x| x.1)
                .unwrap_or_else(|| self.pos(m));
            mates[n_mates] = mp;
            n_mates += 1;
        }

        let carrier_pos = carrier.filter(|&c| self.agents[c].team == team).map(|c| self.pos(c));
        let att_goal = self.goal_centre(team);
        let ball_frac = self.to_frac(team, self.ref_point().0);
        let ball_yfrac = self.y_frac(team, self.ref_point().1);
        let in_final_third = ball_frac > 0.64;

        // Score a candidate spot (purely deterministic & mirror-symmetric).
        let score_spot = |p: (f32, f32)| -> f32 {
            // 1. Open space from nearest opponent (saturates around 7.5m).
            let mut min_opp = 20.0f32;
            for &op in &opps[..n_opps] {
                min_opp = min_opp.min(dist(p, op));
            }
            let space_score = (min_opp / 7.5).min(1.0) * (0.55 + 0.45 * off_ball);

            // 2. Passing-lane clarity from ball carrier (escape cover shadows).
            let mut lane_score = 0.0f32;
            if let Some(cp) = carrier_pos {
                let d_c = dist(cp, p);
                if (6.0..=32.0).contains(&d_c) {
                    let mut min_lane = 5.0f32;
                    for &op in &opps[..n_opps] {
                        let (sd, along) = segment_distance(op, cp, p);
                        if along > 0.12 && along < 0.94 {
                            min_lane = min_lane.min(sd);
                        }
                    }
                    // Smooth reward for stepping out of a <2.4m cover shadow.
                    lane_score = (min_lane / 3.0).min(1.0) * (0.40 + 0.35 * off_ball);
                }
            }

            // 3. Decision-level teammate lane separation (no magnetic repulsion):
            // high-teamwork/off-ball players naturally vacate occupied pockets.
            let mut crowd_pen = 0.0f32;
            let gap = POCKET_TEAMMATE_GAP();
            for &mp in &mates[..n_mates] {
                let dm = dist(p, mp);
                if dm < gap {
                    let overlap = 1.0 - dm / gap;
                    crowd_pen += overlap * overlap * (0.55 + 0.45 * teamwork);
                }
            }

            // 4. Final-third box threat & post focus (emergent near/central/far/cutback).
            let mut box_score = 0.0f32;
            if in_final_third && !hold_back && pos != CB {
                let d_goal = dist(p, att_goal);
                if d_goal < 24.0 {
                    // Reward spots with good sight of goal and not jammed onto the goal line.
                    let pf = self.to_frac(team, p.0);
                    if pf < 0.96 {
                        box_score += (1.0 - d_goal / 24.0) * 0.25 * (0.5 + 0.5 * anticipation);
                    }
                    // Post focus preference when the ball is wide.
                    if (ball_yfrac - 0.5).abs() > 0.22 && matches!(pos, ST | LW | RW | AM) {
                        let py = self.y_frac(team, p.1);
                        let near_side = (py - 0.5) * (ball_yfrac - 0.5) > 0.0;
                        match adv.post_focus {
                            PostFocus::NearPost if near_side => box_score += 0.14,
                            PostFocus::FarPost if !near_side => box_score += 0.14,
                            _ => {}
                        }
                    }
                }
            }

            // 5. Anchor tether (stronger for disciplined roles / low creative freedom).
            let tether_w = if pos == CB || hold_back {
                0.35
            } else {
                (0.24 - 0.08 * creative - 0.08 * (b.roam / 0.08).clamp(0.0, 1.0)).clamp(0.08, 0.38)
            };
            let da = dist(p, anchor) / radius.max(1.0);
            let tether_pen = tether_w * da * da;

            space_score + lane_score + box_score - crowd_pen - tether_pen
        };

        // Mirror-symmetric 9-point local compass stencil in team frame.
        let diag = radius * 0.7071;
        let dx_sign = if team == 0 { 1.0 } else { -1.0 };
        let dy_sign = if team == 0 { 1.0 } else { -1.0 };
        let offsets: [(f32, f32); 9] = [
            (0.0, 0.0),
            (radius * dx_sign, 0.0),
            (-radius * dx_sign, 0.0),
            (0.0, radius * dy_sign),
            (0.0, -radius * dy_sign),
            (diag * dx_sign, diag * dy_sign),
            (diag * dx_sign, -diag * dy_sign),
            (-diag * dx_sign, diag * dy_sign),
            (-diag * dx_sign, -diag * dy_sign),
        ];

        let mut best_p = clamp_spot(anchor);
        let mut best_s = score_spot(best_p);

        // Evaluate previously committed pocket first with decision hysteresis so
        // players commit smoothly to their run instead of micro-twitching
        // (easing stickiness when play stalls so attackers rotate into fresh angles).
        let stick_bonus = POCKET_STICK() * (1.0 - ((dwell - 2.5) / 5.0).clamp(0.0, 0.65));
        if let Some(prev) = a.pocket {
            if dist(prev, anchor) <= radius * 1.35 {
                let cp = clamp_spot(prev);
                let s = score_spot(cp) + stick_bonus;
                if s > best_s {
                    best_s = s;
                    best_p = cp;
                }
            }
        }

        for &(ox, oy) in &offsets[1..] {
            let cand = clamp_spot((anchor.0 + ox, anchor.1 + oy));
            let s = score_spot(cand);
            if s > best_s + 1e-4 {
                best_s = s;
                best_p = cand;
            }
        }

        let moved = dist(best_p, anchor) > 0.75;
        (best_p, moved)
    }
}
