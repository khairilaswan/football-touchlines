//! Shoulder checks use present observations only, without drawing extra RNG.
use super::*;
#[derive(Clone, Copy, Default)]
pub(super) struct Scan {
    next: f32,
    at: Option<f32>,
    outlet: Option<(Id, (f32, f32))>,
    pressure: f32,
    // One open player beyond the ball, observed on the same scan.
    beyond: Option<(usize, Id, (f32, f32))>,
}
fn interval(vision: f32, concentration: f32, fitness: f32, pressure: f32) -> f32 {
    (1.42 - 0.59 * vision - 0.38 * concentration + 0.39 * (1. - fitness) + 0.2 * pressure).clamp(0.38, 2.)
}
impl Engine {
    pub(super) fn scan_pitch(&mut self) {
        if matches!(self.ball, Ball::Dead) {
            for a in &mut self.agents {
                a.scan = Scan::default();
            }
            return;
        }
        let team = self.possession_team;
        for i in 0..self.agents.len() {
            let a = &self.agents[i];
            if !a.on_pitch || a.team != team || a.busy > 0. || self.clock < a.scan.next || dist(self.pos(i), self.ball_pos()) > 32. {
                continue;
            }
            let vision = self.attr(i, |x| x.vision);
            let concentration = self.attr(i, |x| x.concentration);
            let pressure = self.pressure(i, 3.5).min(1.);
            let mut best = 0.;
            let mut outlet = None;
            let mut beyond = None;
            let mut best_threat = self.threat(team, self.pos(i));
            for (j, m) in self.agents.iter().enumerate() {
                if !m.on_pitch || m.team != team || a.player.id == m.player.id {
                    continue;
                }
                let (dx, dy) = (m.x - a.x, m.y - a.y);
                let d = dx.hypot(dy);
                if d < 4. || d > 17. + 20. * vision {
                    continue;
                }
                if dx * a.hx + dy * a.hy > 0.32 * d {
                    // In front of him, remember a possible third man.
                    // Do not infer where the runner will end up.
                    let threat = self.threat(team, self.pos(j));
                    if m.slot.position != GK && m.busy <= 0. && threat > best_threat && self.pressure(j, HOLD_ROOM()) == 0. {
                        best_threat = threat;
                        beyond = Some((j, m.player.id, self.pos(j)));
                    }
                    continue;
                }
                let space = self
                    .agents
                    .iter()
                    .filter(|o| o.on_pitch && o.team != team)
                    .map(|o| (o.x - m.x).powi(2) + (o.y - m.y).powi(2))
                    .fold(49_f32, f32::min)
                    .sqrt();
                let value = (space - 1.6) / (1. + d * 0.06);
                if value > best {
                    outlet = Some((m.player.id, (m.x, m.y)));
                    best = value;
                }
            }
            self.agents[i].scan = Scan { next: self.clock + interval(vision, concentration, a.fitness, pressure), at: Some(self.clock), outlet, pressure, beyond };
        }
    }
    fn scan_weight(&self, at: f32) -> f32 {
        (1. - (self.clock - at) / SCAN_LIFE().max(DT)).clamp(0., 1.)
    }

    // Compare the receiver's own next action with a pass to a third man
    // the carrier saw. Only trust the angle for a short, open lay-off.
    // A stale read falls back to the receiver's ordinary options.
    pub(super) fn link_value(&self, c: usize, m: usize, at: (f32, f32), free: f32, direct: f32) -> f32 {
        let scan = self.agents[c].scan;
        let (Some(when), Some((r, id, seen))) = (scan.at, scan.beyond) else { return direct };
        let mate = &self.agents[m];
        let team = mate.team;
        let run = &self.agents[r];
        if r == m || r == c || run.player.id != id || !run.on_pitch || run.team != team || run.busy > 0.
            || mate.slot.position == GK || mate.busy > 0. || free <= 0. || dist(at, self.pos(m)) > RACE_LEAD()
        {
            return direct;
        }
        let now = self.pos(r);
        let d = dist(at, now);
        let shift = dist(seen, now);
        let confidence = self.scan_weight(when) * (1. - shift / SCAN_SHIFT().max(f32::EPSILON)).max(0.);
        if confidence <= 0. || d < OFFER_SPACE() || d > SUPPORT_RANGE() || self.pressure(r, HOLD_ROOM()) > 0. {
            return direct;
        }
        let facing = ((now.0 - at.0) * mate.hx + (now.1 - at.1) * mate.hy) / d.max(f32::EPSILON);
        let turn = TURN_TIME() * facing.clamp(-1., 1.).acos() / std::f32::consts::PI;
        if free < turn || self.to_frac(team, now.0) > self.offside_line(team).max(self.to_frac(team, at.0)) {
            return direct;
        }
        let gain = self.threat(team, now) + KEEP_VALUE;
        if gain <= direct {
            return direct;
        }
        // The next kick risks a turnover too. No bonus for chaining
        // passes, and no commitment by the actual receiver.
        let success = self.pass_success_from(m, at, r, now).0;
        let cost = self.threat(1 - team, now) + POSS_WORTH() * (self.threat(team, at) + KEEP_VALUE);
        let onward = success * gain - (1. - success) * cost;
        direct + confidence * (onward - direct).max(0.)
    }

    // Weigh the last shoulder check against what can still be seen. A
    // remembered option fades with both elapsed time and displacement.
    pub(super) fn read_pass(&self, c: usize, m: usize, p: (f32, f32), vision: f32, decisions: f32) -> f32 {
        if self.guard == Some(c) {
            return 1.;
        }
        let a = &self.agents[c];
        let b = &self.agents[m];
        let scan = a.scan;
        let Some(at) = scan.at else { return 1. };
        let d = dist(self.pos(c), p).max(1.);
        let forward = ((p.0 - a.x) * a.hx + (p.1 - a.y) * a.hy) / d;
        let blind = (0.35 - forward).clamp(0., 1.);
        let recent = self.scan_weight(at);
        let memory = scan.outlet.filter(|(id, _)| *id == b.player.id).map_or(0., |(_, prev)| recent * (1. - dist(prev, self.pos(m)) / SCAN_SHIFT().max(f32::EPSILON)).max(0.));
        let urgency = scan.pressure * recent;
        let unseen = blind * (1. - memory) * (1. - 0.8 * vision) * (0.12 + 0.22 * urgency);
        let time = (d / 15.).clamp(0.22, 1.35);
        let mut closing = 0_f32;
        let mut opening = 0_f32;
        for o in &self.agents {
            if o.team == a.team || !o.on_pitch {
                continue;
            }
            let (dx, dy) = (p.0 - o.x, p.1 - o.y);
            if dx.abs() > 15. || dy.abs() > 15. {
                continue;
            }
            let now = dx.hypot(dy);
            let future = (dx - time * o.vx).hypot(dy - time * o.vy);
            let change = ((now - future) * 0.28).clamp(-1., 1.);
            closing = closing.max(change * (1. - future / 5.).max(0.));
            opening = opening.max(-change * (1. - now / 4.).max(0.));
        }
        let read = self.anticipation(c) * 0.55 + decisions * 0.45;
        let release = memory * (0.05 + 0.12 * urgency) * vision;
        (1. - unseen + release + read * (0.11 * opening - 0.27 * closing)).clamp(0.57, 1.23)
    }
    // A marked forward can check towards the ball then accelerate across
    // the marker's shoulder. The caller still enforces the run's limits.
    pub(super) fn double_move(&self, i: usize, marker: usize, away: f32, shake: f32) -> f32 {
        let skill = self.attr(i, |a| a.off_ball) * 0.65 + self.attr(i, |a| a.flair) * 0.35;
        let age = self.clock - self.held_at;
        if skill < 0.5 || age > 1.6 || self.beh(i).hold_up {
            return away * shake;
        }
        let change = ((age - 0.25) / 0.42).clamp(0., 1.);
        let burst = (1. + 0.46 * (skill - self.anticipation(marker))).clamp(0.8, 1.25);
        shake * away * (change * burst - (1. - change) * 0.38)
    }
}
#[cfg(test)]
mod tests {
    use super::super::tests::{conditions, with_bench};
    use super::*;
    #[test]
    fn fatigue_and_pressure_slow_scans() {
        assert!(interval(0.8, 0.9, 1., 0.) < interval(0.8, 0.9, 0.4, 1.));
        assert!(interval(0.9, 0.8, 1., 0.) < interval(0.3, 0.3, 1., 0.));
    }
    #[test]
    fn closing_defender_and_fading_scan_change_pass_choice() {
        let mut e = Engine::new(with_bench(1), with_bench(2), conditions(89), false);
        e.guard = None;
        e.clock = 4.;
        for a in &mut e.agents {
            a.x = 96.;
            a.y = 40.;
        }
        let a = &mut e.agents[6];
        a.x = 42.;
        a.y = 30.;
        a.hx = 1.;
        a.hy = 0.;
        e.agents[7].x = 30.;
        e.agents[7].y = 30.;
        e.agents[6].scan = Scan { at: Some(e.clock), outlet: Some((e.agents[7].player.id, (30., 30.))), ..Default::default() };
        e.agents[17].x = 30.;
        e.agents[17].y = 35.;
        e.agents[17].vy = -5.;
        let value = |e: &Engine| e.read_pass(6, 7, (30., 30.), 0.8, 0.8);
        let closing = value(&e);
        e.agents[17].vy = 5.;
        let clear = value(&e);
        assert!(clear > closing);
        e.clock += 3.;
        assert!(clear > value(&e));
    }
}
