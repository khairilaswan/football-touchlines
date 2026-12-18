//! What roles, partnerships and a player's state of mind do to where he
//! stands. Each role with a movement pattern goes somewhere you can see on
//! the pitch, depending on where the ball is: the regista drops between the
//! centre-backs, the mezzala drifts into the half-space and runs the
//! channel, the raumdeuter hunts the gap in the back line. Fractions are of
//! the pitch in the team's own frame (x towards the opponent's goal, y from
//! the left touchline), as in `shape_target`.

use super::*;
use crate::pds::Kind;
use crate::tactics::{DefMovement, Movement, PartnerKind};

crate::knobs! {
    FREEDOM in "engine.role_freedom", group "pds", section "States of mind by role";
    /// Share of a peak state's extra freedom each kind of role takes (creative, all-round, disciplined).
    pub PEAK_BY_ROLE: [f32; 3] = [1.6, 1.0, 0.4] => labels ["Creative roles", "All-round roles", "Disciplined roles"];
    /// Share of a rattled state's "keep it simple" each kind of role takes (creative, all-round, disciplined).
    pub TIGHT_BY_ROLE: [f32; 3] = [0.6, 1.0, 1.4] => labels ["Creative roles", "All-round roles", "Disciplined roles"];
}

/// Moves `v` part of the way to `to`.
fn blend(v: f32, to: f32, w: f32) -> f32 {
    v + (to - v) * w
}

impl Engine {
    /// The role's movement, partnerships and freedom on top of the shape
    /// target `(fx, fy)` of an outfield player.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn role_moves(&self, i: usize, in_possession: bool, slot: Slot, ball: f32, ball_y: f32, fx: f32, fy: f32) -> (f32, f32) {
        let (mut fx, mut fy) = (fx, fy);
        let team = self.agents[i].team;
        let b = self.beh(i);
        // Towards the near touchline: -1 on the left, 1 on the right.
        let out = if slot.y < 0.5 { -1.0 } else { 1.0 };
        let lane = if slot.y < 0.5 { 0.27 } else { 0.73 };
        let touchline = if slot.y < 0.5 { 0.05 } else { 0.95 };
        if in_possession {
            let onside = self.offside_line(team).max(ball) - 0.01;
            match b.movement {
                Movement::None => {}
                Movement::DropBetweenCentreBacks => {
                    if ball < 0.45 {
                        let cb = self.deepest(team, CB).unwrap_or(0.2).max(self.drop_floor(team));
                        fx = blend(fx, cb, 0.85);
                        fy = blend(fy, 0.5, 0.85);
                    } else if ball < 0.6 {
                        fx -= 0.04;
                    }
                }
                Movement::StepIntoMidfield => {
                    if ball > 0.35 {
                        fx = fx.max(ball - 0.06).min(0.62);
                        fy = blend(fy, 0.5, 0.4);
                    }
                }
                Movement::HalfSpaceRun => {
                    fy = blend(fy, lane, 0.75);
                    if ball > 0.55 {
                        fx = (fx + 0.09).min(onside);
                    }
                }
                Movement::Shuttle => {
                    fy = blend(fy, ball_y, 0.35);
                    fx = fx.min(ball + 0.04);
                }
                Movement::LateBoxRun => {
                    if ball > 0.68 {
                        fx = fx.max(0.83).min(onside - 0.03);
                        fy = blend(fy, 0.5, 0.5);
                    } else if ball < 0.55 {
                        fx -= 0.05;
                    }
                }
                Movement::BoxCrash => {
                    if ball > 0.6 {
                        fx = fx.max(0.87).min(onside);
                        fy = blend(fy, 0.5 + 0.07 * out, 0.6);
                    }
                }
                Movement::StayCentral => {
                    fy = blend(fy, 0.5, 0.85);
                    fx = blend(fx, (ball + 0.15).clamp(0.5, 0.78), 0.7);
                }
                Movement::FreeRoam => {
                    fy = blend(fy, ball_y, 0.45);
                    fx = blend(fx, (ball + 0.1).min(onside), 0.3);
                }
                Movement::HuntSpace => {
                    if ball > 0.45 {
                        if let Some(gap) = self.back_line_gap(team, fy) {
                            fy = blend(fy, gap, 0.7);
                        }
                        if ball > 0.6 {
                            fx = fx.max(onside - 0.02);
                        }
                    }
                }
                Movement::Overlap => {
                    if (ball_y - 0.5) * out > 0.05 && ball > 0.4 {
                        fx = fx.max((ball + 0.1).min(onside));
                        fy = blend(fy, touchline, 0.7);
                    }
                }
                Movement::InsideDrift => {
                    if ball > 0.5 {
                        fy = blend(fy, lane, 0.6);
                    }
                }
                Movement::StayWide => {
                    fy = blend(fy, touchline, 0.7);
                    fx = fx.max((ball + 0.1).min(onside));
                }
            }
            // The centre-backs split when a teammate drops between them.
            if slot.position == CB && ball < 0.45 && self.has_dropper(team, i) {
                fy = 0.5 + (fy - 0.5) * 1.4;
            }
        } else {
            match b.def_movement {
                DefMovement::None => {}
                DefMovement::Sweep => {
                    let line = self.deepest_other(team, i).unwrap_or(fx);
                    fx = fx.min(line - 0.04);
                    fy = blend(fy, 0.5, 0.4);
                }
                DefMovement::CoverWide => {
                    if (ball_y - 0.5) * out > 0.15 {
                        fy = blend(fy, ball_y, 0.35);
                    }
                }
            }
        }
        let (fx, fy) = self.partner_moves(i, in_possession, slot, ball, ball_y, fx, fy);
        // A player in the zone takes more freedom; a rattled one keeps it simple.
        let free = self.freedom(i);
        if in_possession && free > 1.0 {
            let f = free - 1.0;
            return (fx + 0.15 * f * (self.clock * 0.23 + i as f32 * 1.9).sin(), fy + 0.25 * f * (self.clock * 0.19 + i as f32).cos());
        }
        if in_possession && free < 1.0 {
            // Stays nearer the spot in the shape.
            let f = 1.0 - free;
            return (blend(fx, slot.x + (ball - 0.5) * 0.55 + 0.1, f), blend(fy, slot.y, f));
        }
        (fx, fy)
    }

    /// Partnerships: two linked players move off each other.
    #[allow(clippy::too_many_arguments)]
    fn partner_moves(&self, i: usize, in_possession: bool, slot: Slot, ball: f32, ball_y: f32, fx: f32, fy: f32) -> (f32, f32) {
        let (mut fx, mut fy) = (fx, fy);
        let team = self.agents[i].team;
        let k = self.agents[i].k as u8;
        let parts = &self.instr(team).advanced.partnerships;
        if parts.is_empty() {
            return (fx, fy);
        }
        let onside = self.offside_line(team).max(ball) - 0.01;
        for p in parts.iter().filter(|p| p.a == k || p.b == k) {
            let first = p.a == k;
            let other = if first { p.b } else { p.a };
            let Some(m) = self.on_pitch(team).into_iter().find(|&j| self.agents[j].k == usize::from(other)) else { continue };
            match (p.kind, in_possession) {
                (PartnerKind::SwitchFlanks, true) => {
                    // Every ninety seconds or so they swap sides.
                    if ((self.clock / 90.0) as i32) % 2 == 1 {
                        fy = 1.0 - fy;
                    }
                }
                (PartnerKind::DropAndRun, true) => {
                    if first {
                        fx = (fx - 0.1).max(ball - 0.1);
                    } else if ball > 0.4 {
                        fx = fx.max(onside);
                    }
                }
                (PartnerKind::Overlap, true) => {
                    let out = if slot.y < 0.5 { -1.0 } else { 1.0 };
                    if (ball_y - 0.5) * out > 0.05 && ball > 0.45 {
                        if first {
                            fx = fx.max((ball + 0.08).min(onside));
                            fy = blend(fy, if out < 0.0 { 0.05 } else { 0.95 }, 0.7);
                        } else {
                            fy = blend(fy, if out < 0.0 { 0.3 } else { 0.7 }, 0.6);
                        }
                    }
                }
                (PartnerKind::CoverPair, false) => {
                    if first {
                        fx += 0.03;
                    } else {
                        fx -= 0.03;
                        fy = blend(fy, 0.5, 0.25);
                    }
                }
                (PartnerKind::OneTwo, true) => {
                    if let Ball::Held(c) = self.ball {
                        if c == m {
                            let mp = self.pos(m);
                            let (mx, my) = (self.to_frac(team, mp.0), self.y_frac(team, mp.1));
                            fx = blend(fx, mx + 0.06, 0.25);
                            fy = blend(fy, my, 0.25);
                        }
                    }
                }
                _ => {}
            }
        }
        (fx, fy)
    }

    /// How far forward the deepest teammate at `pos` stands.
    fn deepest(&self, team: usize, pos: Position) -> Option<f32> {
        self.on_pitch(team).into_iter().filter(|&j| self.agents[j].slot.position == pos).map(|j| self.to_frac(team, self.agents[j].x)).reduce(f32::min)
    }

    /// The deepest outfield teammate other than `i`.
    pub(super) fn deepest_other(&self, team: usize, i: usize) -> Option<f32> {
        self.on_pitch(team).into_iter().filter(|&j| j != i && self.agents[j].slot.position != GK).map(|j| self.to_frac(team, self.agents[j].x)).reduce(f32::min)
    }

    /// Whether a teammate other than `i` drops between the centre-backs.
    fn has_dropper(&self, team: usize, i: usize) -> bool {
        self.on_pitch(team).into_iter().any(|j| j != i && self.beh(j).movement == Movement::DropBetweenCentreBacks)
    }

    /// The middle of the widest gap in the opponent's back line (its four
    /// deepest outfielders), favouring gaps near `near`.
    fn back_line_gap(&self, team: usize, near: f32) -> Option<f32> {
        let mut line: Vec<(f32, f32)> = self
            .on_pitch(1 - team)
            .into_iter()
            .filter(|&o| self.agents[o].slot.position != GK)
            .map(|o| (self.to_frac(team, self.agents[o].x), self.y_frac(team, self.pos(o).1)))
            .collect();
        line.sort_by(|a, b| b.0.total_cmp(&a.0));
        let mut ys: Vec<f32> = line.iter().take(4).map(|p| p.1).collect();
        if ys.len() < 2 {
            return None;
        }
        ys.sort_by(f32::total_cmp);
        ys.windows(2)
            .map(|w| ((w[0] + w[1]) / 2.0, w[1] - w[0]))
            .filter(|(c, _)| (0.15..=0.85).contains(c))
            .max_by(|a, b| (a.1 - 0.5 * (a.0 - near).abs()).total_cmp(&(b.1 - 0.5 * (b.0 - near).abs())))
            .map(|(c, _)| c)
    }

    /// How much freedom a player takes from his state of mind: above 1 in
    /// the zone or flying, below 1 when rattled or nervous, 1 otherwise.
    pub(super) fn freedom(&self, i: usize) -> f32 {
        const FREE: [Kind; 5] = [Kind::InTheZone, Kind::AdrenalineRush, Kind::OnSong, Kind::Inspired, Kind::HatTrickHero];
        const TIGHT: [Kind; 6] = [Kind::Rattled, Kind::NervousDebut, Kind::ContagiousFear, Kind::Deflated, Kind::BigGameNerves, Kind::PressureCooker];
        let a = &self.agents[i];
        let live = |k: Kind| a.live.iter().any(|s| s.kind == k);
        let before = |k: Kind| a.player.pds.states.iter().any(|s| s.kind == k);
        // How much it shows depends on the role: a trequartista on song
        // roams far more than an anchor, who keeps his post.
        let kind = a.plan.role.temperament().index();
        let tight = (1.0 + (crate::pds::tuning::live::ROLE_TIGHT() - 1.0) * TIGHT_BY_ROLE()[kind]).clamp(0.1, 1.0);
        let free = (1.0 + (crate::pds::tuning::live::ROLE_FREE() - 1.0) * PEAK_BY_ROLE()[kind]).clamp(1.0, 3.0);
        // What happens in the match outweighs the state he brought into it:
        // nerves before kick-off give way to a player in the zone.
        if FREE.iter().any(|&k| live(k)) {
            free
        } else if TIGHT.iter().any(|&k| live(k)) {
            tight
        } else if TIGHT.iter().any(|&k| before(k)) {
            tight
        } else if FREE.iter().any(|&k| before(k)) {
            free
        } else {
            1.0
        }
    }

    /// Whether two players are partners in their team's tactic.
    pub(super) fn partners(&self, a: usize, b: usize) -> Option<PartnerKind> {
        let team = self.agents[a].team;
        if self.agents[b].team != team {
            return None;
        }
        let (ka, kb) = (self.agents[a].k as u8, self.agents[b].k as u8);
        self.instr(team).advanced.partnerships.iter().find(|p| (p.a == ka && p.b == kb) || (p.a == kb && p.b == ka)).map(|p| p.kind)
    }
}
