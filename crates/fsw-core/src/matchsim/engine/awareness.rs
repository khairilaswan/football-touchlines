//! Shoulder checks use present observations only, without drawing extra RNG.
use super::*;

#[derive(Clone, Copy)]
struct Sight {
    slot: usize,
    id: Id,
    at: (f32, f32),
}

#[derive(Clone, Copy, Default)]
pub(super) struct Scan {
    next: f32,
    at: Option<f32>,
    outlet: Option<(Id, (f32, f32))>,
    pressure: f32,
    // First look upfield and a second angle. Both can go stale.
    beyond: [Option<Sight>; 2],
    marker: Option<Sight>,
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
            let mut outlet_slot = None;
            let mut beyond = [None; 2];
            let here = self.threat(team, self.pos(i));
            let mut best_threat = here;
            let mut next = f32::NEG_INFINITY;
            let mut marker = None;
            let mut nearest = SHOULDER_RANGE();
            let role = self.beh(i);
            let seek_run = role.through > 1. || (role.risk > 1. && !role.hold_up);
            for (j, m) in self.agents.iter().enumerate() {
                if !m.on_pitch || i == j {
                    continue;
                }
                let (dx, dy) = (m.x - a.x, m.y - a.y);
                let d = dx.hypot(dy);
                let sight = Sight { slot: j, id: m.player.id, at: (m.x, m.y) };
                if m.team != team {
                    // A beaten defender cannot challenge until he recovers
                    // and must not hide an active blind-side marker.
                    if m.beaten_timer <= 0. && d < nearest && dx * a.hx + dy * a.hy < 0. {
                        nearest = d;
                        marker = Some(sight);
                    }
                    continue;
                }
                if d < 4. || d > 17. + 20. * vision {
                    continue;
                }
                if dx * a.hx + dy * a.hy > 0.32 * d {
                    // In front of him, remember a possible third man.
                    // Do not infer where the runner will end up.
                    let threat = self.threat(team, self.pos(j));
                    if m.slot.position == GK || m.busy > 0. || threat <= here || self.pressure(j, HOLD_ROOM()) > 0. {
                        continue;
                    }
                    // Which player gets the second glance? A player
                    // looking for a through ball tracks the other high
                    // run. A link player checks a nearer outlet. Both
                    // still price the actual pass the same way.
                    let other = if threat > best_threat {
                        best_threat = threat;
                        beyond[0].replace(sight)
                    } else {
                        Some(sight)
                    };
                    if let Some(other) = other {
                        let priority = if seek_run { self.threat(team, other.at) } else { -dist(self.pos(i), other.at) };
                        if priority > next {
                            next = priority;
                            beyond[1] = Some(other);
                        }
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
                    outlet_slot = Some(j);
                    best = value;
                }
            }
            // Sparse looks are presentation data only. No decision, contact
            // or extra RNG draw belongs in the recording path.
            if self.record {
                if let Some(target) = marker.map(|s| s.slot).or(outlet_slot).or_else(|| beyond[0].map(|s| s.slot)) {
                    self.scans.push([self.step / FRAME_EVERY, i as u32, target as u32]);
                }
            }
            self.agents[i].scan =
                Scan { next: self.clock + interval(vision, concentration, a.fitness, pressure), at: Some(self.clock), outlet, pressure, beyond, marker };
        }
    }
    fn scan_weight(&self, i: usize, at: f32) -> f32 {
        let read = (self.attr(i, |a| a.concentration) + self.attr(i, |a| a.decisions)) / 2.;
        let life = SCAN_LIFE() + SCAN_RECALL() * (read.clamp(0., 1.) - TYPICAL_READ);
        (1. - (self.clock - at) / life.max(DT)).clamp(0., 1.)
    }

    // Only the man actually seen can reduce the blind-side error.
    // A substitute in the same slot inherits neither the sighting nor
    // the player's own scan. Departure from the observed spot matters.
    pub(super) fn recalls_marker(&self, c: usize, o: usize) -> f32 {
        let scan = self.agents[c].scan;
        let (Some(at), Some(seen)) = (scan.at, scan.marker) else { return 0. };
        if seen.slot != o || self.agents[o].player.id != seen.id {
            return 0.;
        }
        let moved = dist(seen.at, self.pos(o));
        self.scan_weight(c, at) * (1. - moved / SCAN_SHIFT().max(f32::EPSILON)).max(0.)
    }

    // Estimate a visible runner's position from his current movement.
    // The cover still keeps his depth and cannot read the runner's plan.
    pub(super) fn read_cover_run(&self, i: usize, o: usize, ball: (f32, f32)) -> (f32, f32) {
        let defender = &self.agents[i];
        let runner = &self.agents[o];
        let p = self.pos(o);
        let facing = (p.0 - defender.x) * defender.hx + (p.1 - defender.y) * defender.hy;
        if facing < 0. || runner.busy > 0. {
            return p;
        }
        let d = dist(ball, p);
        let horizon = self.ground_time_to(runner.team, d, d).min(COVER_FORECAST().max(0.));
        let time = horizon * self.anticipation(i).clamp(0., 1.);
        ((p.0 + runner.vx * time).clamp(0., self.length()), (p.1 + runner.vy * time).clamp(0., self.width()))
    }

    // A more secure first touch can be taken on the half-turn.
    pub(super) fn turn_to_play(&self, i: usize, facing: f32) -> f32 {
        let control = (self.attr(i, |a| a.first_touch) + self.attr_or(i, |a| a.technique, |a| a.first_touch)) / 2.;
        let angle = facing.clamp(-1., 1.).acos() / std::f32::consts::PI;
        TURN_TIME() * angle * (1. + TYPICAL_READ - control.clamp(0., 1.))
    }

    // Compare the receiver's own next action with a pass to a third man
    // the carrier saw. Only trust the angle for a short, open lay-off.
    // A stale read falls back to the receiver's ordinary options.
    pub(super) fn link_value(&self, c: usize, m: usize, at: (f32, f32), free: f32, direct: f32) -> f32 {
        let scan = self.agents[c].scan;
        let Some(when) = scan.at else { return direct };
        let recall = self.scan_weight(c, when);
        if recall <= 0. || free <= 0. {
            return direct;
        }
        scan.beyond.into_iter().flatten().fold(direct, |best, run| best.max(self.onward_value(m, at, free, direct, recall, run)))
    }

    fn onward_value(&self, m: usize, at: (f32, f32), free: f32, direct: f32, recall: f32, sight: Sight) -> f32 {
        let Sight { slot: r, id, at: seen } = sight;
        let mate = &self.agents[m];
        let team = mate.team;
        let run = &self.agents[r];
        if r == m
            || run.player.id != id
            || !run.on_pitch
            || run.team != team
            || run.busy > 0.
            || mate.slot.position == GK
            || mate.busy > 0.
            || dist(at, self.pos(m)) > RACE_LEAD()
        {
            return direct;
        }
        let now = self.pos(r);
        let d = dist(at, now);
        let shift = dist(seen, now);
        let confidence = recall * (1. - shift / SCAN_SHIFT().max(f32::EPSILON)).max(0.);
        if confidence <= 0. || d < OFFER_SPACE() || d > SUPPORT_RANGE() || self.pressure(r, HOLD_ROOM()) > 0. {
            return direct;
        }
        let facing = ((now.0 - at.0) * mate.hx + (now.1 - at.1) * mate.hy) / d.max(f32::EPSILON);
        let turn = self.turn_to_play(m, facing);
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
    pub(super) fn read_pass(&self, c: usize, m: usize, p: (f32, f32), vision: f32, decisions: f32, arrival: f32) -> f32 {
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
        let recent = self.scan_weight(c, at);
        let memory = scan
            .outlet
            .filter(|(id, _)| *id == b.player.id)
            .map_or(0., |(_, prev)| recent * (1. - dist(prev, self.pos(m)) / SCAN_SHIFT().max(f32::EPSILON)).max(0.));
        let urgency = scan.pressure * recent;
        let unseen = blind * (1. - memory) * (1. - 0.8 * vision) * (0.12 + 0.22 * urgency);
        let time = arrival.clamp(0.22, 1.35);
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
        let value = |e: &Engine| e.read_pass(6, 7, (30., 30.), 0.8, 0.8, e.ground_time(0, 12.));
        let closing = value(&e);
        e.agents[17].vy = 5.;
        let clear = value(&e);
        assert!(clear > closing);
        e.clock += 3.;
        assert!(clear > value(&e));
    }

    fn picture() -> Engine {
        let mut e = Engine::new(with_bench(1), with_bench(2), conditions(89), false);
        e.restart = None;
        e.guard = None;
        e.ball = Ball::Held(6);
        e.possession_team = 0;
        (e.bx, e.by) = (46., 34.);
        for a in &mut e.agents {
            (a.x, a.y) = if a.team == 0 { (3., 5.) } else { (100., 5.) };
            (a.hx, a.hy) = (1., 0.);
        }
        (e.agents[6].x, e.agents[6].y) = (46., 34.);
        e
    }

    #[test]
    fn beaten_opponent_does_not_displace_the_live_marker() {
        let mut e = picture();
        (e.agents[12].x, e.agents[12].y) = (44., 34.);
        (e.agents[13].x, e.agents[13].y) = (42., 34.);
        e.agents[12].beaten_timer = 0.9;
        e.scan_pitch();
        assert_eq!(e.recalls_marker(6, 12), 0.);
        assert_eq!(e.recalls_marker(6, 13), 1.);
        e.agents[12].beaten_timer = 0.;
        e.clock += 3.;
        e.scan_pitch();
        assert_eq!(e.recalls_marker(6, 12), 1.);
    }

    #[test]
    fn recall_belongs_to_the_spotted_opponent_and_fades() {
        let mut e = picture();
        (e.agents[12].x, e.agents[12].y) = (42., 34.);
        (e.agents[13].x, e.agents[13].y) = (50., 34.);
        e.scan_pitch();
        assert_eq!(e.recalls_marker(6, 12), 1.);
        assert_eq!(e.recalls_marker(6, 13), 0.);
        e.clock += 1.;
        e.agents[6].eff.concentration = 35;
        let weak = e.recalls_marker(6, 12);
        e.agents[6].eff.concentration = 95;
        let strong = e.recalls_marker(6, 12);
        assert!(0. < weak && weak < strong && strong < 1.);
        e.agents[12].x += 2.;
        assert!(e.recalls_marker(6, 12) < strong);
        e.agents[12].player.id += 50;
        assert_eq!(e.recalls_marker(6, 12), 0.);
    }

    #[test]
    fn different_roles_notice_different_second_options_in_the_same_scene() {
        let mut e = picture();
        for (i, x) in [(7, 53.), (8, 58.), (9, 65.)] {
            (e.agents[i].x, e.agents[i].y) = (x, 34.);
        }
        e.agents[6].behaviour.risk = 1.;
        e.agents[6].behaviour.through = 1.;
        e.scan_pitch();
        assert_eq!(e.agents[6].scan.beyond.map(|s| s.unwrap().slot), [9, 7]);
        e.agents[6].behaviour.through = 1.2;
        e.clock += 3.;
        e.scan_pitch();
        assert_eq!(e.agents[6].scan.beyond.map(|s| s.unwrap().slot), [9, 8]);
    }

    #[test]
    fn technique_helps_only_when_a_change_of_heading_is_needed() {
        let mut e = picture();
        e.agents[7].eff.technique = 25;
        let slow = e.turn_to_play(7, 0.);
        e.agents[7].eff.technique = 90;
        assert!(e.turn_to_play(7, 0.) < slow);
        assert_eq!(e.turn_to_play(7, 1.), 0.);
        // Old saves lack the base attribute as well as its effective value.
        e.agents[7].player.attributes.technique = 0;
        e.agents[7].eff.technique = 0;
        let fallback = e.turn_to_play(7, -1.);
        e.agents[7].player.attributes.technique = e.agents[7].player.attributes.first_touch;
        e.agents[7].eff.technique = e.agents[7].eff.first_touch;
        assert_eq!(e.turn_to_play(7, -1.), fallback);
    }

    #[test]
    fn defender_can_only_anticipate_visible_movement() {
        let mut e = picture();
        (e.agents[18].x, e.agents[18].y) = (49., 34.);
        (e.agents[9].x, e.agents[9].y) = (55., 36.);
        e.agents[9].vy = 4.;
        e.agents[18].eff.anticipation = 30;
        let early = e.read_cover_run(18, 9, e.ball_pos());
        e.agents[18].eff.anticipation = 90;
        let alert = e.read_cover_run(18, 9, e.ball_pos());
        assert!(alert.1 > early.1 && early.1 > 36.);
        assert!(alert.1 <= 36. + 4. * COVER_FORECAST());
        e.agents[18].hx = -1.;
        assert_eq!(e.read_cover_run(18, 9, e.ball_pos()), e.pos(9));
    }
}
