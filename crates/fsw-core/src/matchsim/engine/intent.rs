//! A side can break a press without winning possession again. Compare
//! the current pitch with a recent observation, never with a future play.
use super::*;
use crate::tactics::{Movement, PartnerKind};

#[derive(Clone, Copy)]
pub(super) struct PressPicture {
    team: usize,
    at: f32,
    depth: f32,
    back: usize,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Duty {
    Link,
    Cover,
    Width,
    Stretch,
}

impl Engine {
    pub(super) fn clear_reception(&mut self) {
        self.received_at = f32::NEG_INFINITY;
        self.received_back = false;
        self.received_sideways = false;
        self.received_by_full_back = false;
        self.received_weak = false;
        self.received_slow = false;
    }

    pub(super) fn set_possession(&mut self, team: usize) {
        if self.possession_team == team && self.ball != Ball::Dead {
            return;
        }
        self.clear_reception();
        self.possession_team = team;
        self.press_picture = None;
        self.runner = [None; 2];
        self.overlap = None;
        self.support.clear();
        self.support_for = None;
        for a in &mut self.agents {
            a.scan = Default::default();
        }
    }

    pub(super) fn defenders_back(&self, team: usize, goal: (f32, f32), depth: f32) -> usize {
        self.agents.iter().filter(|o| o.on_pitch && o.team != team && o.slot.position != GK && dist((o.x, o.y), goal) < depth).count()
    }

    // A switch or a release through midfield can remove a line, even
    // several passes after a regain. A recycled ball into a set block
    // cannot. Both sides see the same opening for runs and recovery.
    pub(super) fn read_breakout(&mut self, carrier: Option<usize>) -> bool {
        let Some(c) = carrier else { return false };
        let a = &self.agents[c];
        let team = a.team;
        if self.guard == Some(c) || a.slot.position == GK || self.restart.is_some() {
            self.press_picture = None;
            return false;
        }
        let goal = self.goal_centre(team);
        let p = self.pos(c);
        let depth = dist(p, goal);
        if self.pressure(c, HOLD_ROOM()) > 0. {
            self.press_picture = Some(PressPicture { team, at: self.clock, depth, back: self.defenders_back(team, goal, depth) });
            return false;
        }
        let Some(then) = self.press_picture else { return false };
        if then.team != team || self.clock - then.at >= PRESS_MEMORY() {
            self.press_picture = None;
            return false;
        }
        if then.depth - depth <= HOLD_ROOM() || depth <= HOLD_ROOM() {
            return false;
        }
        let back = self.defenders_back(team, goal, depth);
        let stride = HOLD_ROOM() / depth;
        let ahead = (p.0 + (goal.0 - p.0) * stride, p.1 + (goal.1 - p.1) * stride);
        back < then.back && (back as f32) < BREAK_BACK() && self.pressure_at(team, ahead, HOLD_ROOM()) == 0.
    }

    pub(super) fn covering_attack(&self, i: usize) -> bool {
        let n = self.instr(self.agents[i].team).advanced.rest_defence;
        self.beh(i).stay_back || (n > 0 && self.in_rest_defence(i, n))
    }

    // Classify only the neighbours already considered by plan_support,
    // on its existing cadence. Leave the last high player in his normal
    // run if a marker follows him or he is going beyond a short option.
    pub(super) fn support_duties(&self, c: usize, mates: &[(f32, usize)]) -> Vec<Duty> {
        let team = self.agents[c].team;
        let cp = self.pos(c);
        let depth = |i: usize| self.to_frac(team, self.agents[i].x);
        let high = mates
            .iter()
            .map(|&(_, i)| i)
            .filter(|&i| matches!(self.agents[i].slot.position, ST | LW | RW | AM) && !self.beh(i).hold_up)
            .filter(|&i| (depth(i) - depth(c)) * self.length() > OFFER_SPACE())
            .max_by(|&i, &j| depth(i).total_cmp(&depth(j)));
        let mid = self.width() / 2.;
        mates
            .iter()
            .map(|&(_, i)| {
                let a = &self.agents[i];
                let b = self.beh(i);
                if self.covering_attack(i) {
                    Duty::Cover
                } else if self.runner[team].is_some_and(|(r, until)| r == i && self.clock < until)
                    || self.overlap.is_some_and(|(r, _)| r == i)
                    || (high == Some(i) && mates.len() > SUPPORT_N() && (self.pressure(i, HOLD_ROOM()) > 0. || a.vx * (self.attack_goal_x(team) - a.x) > 0.))
                {
                    Duty::Stretch
                } else if (b.weak_side || matches!(a.slot.position, LW | RW | LB | RB))
                    && (a.y - mid) * (cp.1 - mid) < 0.
                    && (a.y - mid).abs() > self.width() * (0.5 - OUTLET_WIDTH())
                {
                    Duty::Width
                } else {
                    Duty::Link
                }
            })
            .collect()
    }

    // One player offers the next angle beyond the short pair. A marked
    // forward can take his marker away from the ball-to-goal corridor.
    // After a break the same space can be attacked by an unmarked runner.
    // Project a destination, never the marker's response or the next kick.
    pub(super) fn channel_run(&self, c: usize, breaking: bool) -> Option<(usize, (f32, f32))> {
        let team = self.agents[c].team;
        let cp = self.pos(c);
        let goal = self.goal_centre(team);
        let go = breaking && self.instr(team).on_win != OnWin::HoldShape;
        if !go && self.support.is_empty() {
            return None;
        }
        let line = self.offside_line(team).max(self.to_frac(team, self.bx));
        let dir = if team == 0 { 1. } else { -1. };
        let step = OFFER_SPACE();
        let mut best: Option<(f32, usize, (f32, f32))> = None;
        for i in self.on_pitch(team) {
            let a = &self.agents[i];
            let p = self.pos(i);
            if i == c || a.busy > 0. || !matches!(a.slot.position, ST | LW | RW | AM | CM)
                || self.beh(i).hold_up || self.covering_attack(i) || self.beh(i).weak_side
                || self.runner[team].is_some_and(|(r, until)| r == i && self.clock < until)
                || self.support.iter().any(|&(m, _)| m == i) || dist(p, cp) > SUPPORT_RANGE()
                || (p.0 - cp.0) * dir < 0. || self.to_frac(team, p.0) > line
            {
                continue;
            }
            let marked = self.pressure(i, HOLD_ROOM()) > 0.;
            let corridor = segment_distance(p, cp, goal).0;
            if (!go && !marked) || (marked && corridor > step) {
                continue;
            }
            let forward = ((line - self.to_frac(team, p.0)) * self.length()).min(step);
            if !marked && forward < step {
                continue;
            }
            // Stay on the same shoulder as the lane opens. A runner
            // already clear of the carrier's corridor can go straight.
            let side = if p.1 < cp.1 { -1. } else { 1. };
            let offsets = if !marked && corridor >= step { [0., side] } else { [side, -side] };
            for offset in offsets {
                let spot = (p.0 + dir * forward, p.1 + offset * step);
                if !(step..=self.width() - step).contains(&spot.1) || !(0.0..=self.length()).contains(&spot.0)
                    || !self.can_show(c, i, spot, Duty::Link) || self.pressure_at(team, spot, HOLD_ROOM()) > 0.
                {
                    continue;
                }
                let width = segment_distance(spot, cp, goal).0;
                if marked && width <= corridor {
                    continue;
                }
                // Prefer a clear path out of the carrier's lane for a
                // decoy, or an open passing angle on the break.
                let score = if marked { width / self.width() } else { self.pass_success(c, i, spot).0 };
                if best.is_none_or(|(v, _, _)| score > v) {
                    best = Some((score, i, spot));
                }
            }
        }
        best.map(|(_, i, spot)| (i, spot))
    }

    /// A full-back running past a team-mate who has the ball on his flank:
    /// outside him when there is room to the touchline, else inside him. He
    /// goes when a pass to him up there is worth enough more than staying
    /// (`OVERLAP_GAIN`) and the men left behind the ball still outnumber the
    /// opponents there. Once he has gone he sees it through, also when the
    /// ball goes inside, until it is over on the other flank or he is worth
    /// more where he is.
    pub(super) fn overlap_run(&self, c: usize) -> Option<(usize, (f32, f32))> {
        let team = self.agents[c].team;
        let cp = self.pos(c);
        let (l, w) = (self.length(), self.width());
        let mid = w / 2.;
        let wide = w * (0.5 - OUTLET_WIDTH());
        let instr = self.instr(team);
        let dir = if team == 0 { 1. } else { -1. };
        let depth = |p: (f32, f32)| self.to_frac(team, p.0);
        let ball = depth(cp);
        let line = self.offside_line(team).max(ball);
        let theirs = self.agents.iter().filter(|o| o.on_pitch && o.team != team && o.slot.position != GK && depth((o.x, o.y)) < ball).count();
        let mut best: Option<(f32, usize, (f32, f32))> = None;
        for i in self.on_pitch(team) {
            let a = &self.agents[i];
            let p = self.pos(i);
            let b = self.beh(i);
            let running = self.overlap.is_some_and(|(r, _)| r == i);
            let side = if a.slot.y < 0.5 { -1. } else { 1. } * dir;
            let near = (cp.1 - mid) * side;
            if near < if running { -wide } else { wide } || i == c || !matches!(a.slot.position, LB | RB) || a.busy > 0. || (p.1 - mid) * side <= 0.
                || self.covering_attack(i) || b.weak_side
                || (!running && (depth(p) > ball || self.support.iter().any(|&(m, _)| m == i)))
            {
                continue;
            }
            let cover = self.on_pitch(team).into_iter().filter(|&m| m != i && m != c && self.agents[m].slot.position != GK && depth(self.pos(m)) < ball).count();
            if !running && cover <= theirs {
                continue;
            }
            let right = a.slot.position == RB;
            let paired = instr.advanced.partnerships.iter().any(|x| x.kind == PartnerKind::Overlap && usize::from(x.a) == a.k);
            let (over, under) = (instr.overlaps(right) || b.movement == Movement::Overlap || paired, instr.underlaps(right));
            let told = if over || under { OVERLAP_TOLD() } else { 1. };
            let keen = self.graft(i) * (0.5 + f32::from(instr.mentality) / 100.) * (1. + b.runs);
            let need = OVERLAP_GAIN() * told / keen.max(0.2) * if running { 0. } else { 1. };
            // Either way the ball comes when he is there to meet it.
            let worth = |s: (f32, f32)| self.pass_read_timed(c, cp, i, s, true).odds * (self.threat(team, s) + KEEP_VALUE);
            let here = worth(p);
            let up = (ball + OVERLAP_AHEAD() / l).min(line - 1. / l).min(b.max_x);
            if up <= ball + 0.02 {
                continue;
            }
            let x = cp.0 + dir * (up - ball) * l;
            let outside = mid + side * (mid - 3.);
            let mut ways = Vec::with_capacity(2);
            if (outside - cp.1).abs() >= OFFER_SPACE() && !under {
                ways.push(outside);
            } else if !over && near >= wide {
                ways.push(cp.1 - side * 2. * OFFER_SPACE());
            }
            for y in ways {
                let s = (x, y);
                if b.zone.is_some_and(|z| !(z.x0..=z.x1).contains(&up) || !(z.y0..=z.y1).contains(&self.y_frac(team, y)))
                    || (!running
                        && (self.reach_time(i, s, 0.) > OVERLAP_TIME()
                            || self.pressure_at(team, s, HOLD_ROOM()) > 0.
                            || self.on_pitch(team).into_iter().any(|m| m != i && m != c && dist(self.pos(m), s) < 1.5 * OFFER_SPACE())))
                {
                    continue;
                }
                let gain = worth(s) - here;
                if gain > need && best.is_none_or(|v| gain > v.0) {
                    best = Some((gain, i, s));
                }
            }
        }
        best.map(|(_, i, s)| (i, s))
    }

    pub(super) fn can_show(&self, c: usize, i: usize, s: (f32, f32), duty: Duty) -> bool {
        let a = &self.agents[i];
        let team = a.team;
        let mid = self.width() / 2.;
        match duty {
            Duty::Stretch => return false,
            Duty::Cover if self.to_frac(team, s.0) > self.to_frac(team, self.pos(c).0) => return false,
            Duty::Width if (s.1 - mid) * (a.y - mid).signum() < self.width() * (0.5 - OUTLET_WIDTH()) => return false,
            _ => {}
        }
        if let Some(z) = self.beh(i).zone {
            if !(z.x0..=z.x1).contains(&self.to_frac(team, s.0)) || !(z.y0..=z.y1).contains(&self.y_frac(team, s.1)) {
                return false;
            }
        }
        // Two options along one ray are still one lane for a presser.
        let cp = self.pos(c);
        if self.support.iter().any(|&(_, other)| {
            let (near, far) = if dist(cp, s) < dist(cp, other) { (s, other) } else { (other, s) };
            segment_distance(near, cp, far).0 < OFFER_SPACE()
        }) {
            return false;
        }
        !self.agents.iter().enumerate().any(|(j, mate)| j != i && j != c && mate.on_pitch && mate.team == team && dist((mate.x, mate.y), s) < OFFER_SPACE())
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{conditions, with_bench};
    use super::*;

    fn setup() -> Engine {
        let mut e = Engine::new(with_bench(1), with_bench(2), conditions(11), false);
        e.restart = None;
        e.guard = None;
        e.ball = Ball::Held(6);
        e.possession_team = 0;
        e.clock = 40.;
        e.bx = 64.;
        e.by = 34.;
        for a in &mut e.agents {
            (a.x, a.y) = if a.team == 0 { (10., 5.) } else { (100., 5.) };
            (a.hx, a.hy) = (1., 0.);
        }
        (e.agents[6].x, e.agents[6].y) = (64., 34.);
        (e.agents[7].x, e.agents[7].y) = (72., 34.);
        (e.agents[9].x, e.agents[9].y) = (84., 34.);
        e
    }

    #[test]
    fn a_recent_scan_can_reveal_an_onward_pass_only_if_there_is_time_to_turn() {
        let mut e = setup();
        e.scan_pitch();
        let direct = e.threat(0, e.pos(7)) + KEEP_VALUE;
        let read = |e: &Engine| e.link_value(6, 7, e.pos(7), 0.4, direct);
        let ready = read(&e);
        assert!(ready > direct, "{ready} vs {direct}");
        e.agents[7].hx = -1.;
        assert_eq!(read(&e), direct);
        e.agents[7].hx = 1.;
        e.clock += SCAN_LIFE() / 2.;
        assert!(read(&e) > direct && read(&e) < ready);
        e.agents[9].y += SCAN_SHIFT();
        assert_eq!(read(&e), direct);
        e.agents[9].y = 34.;
        (e.agents[12].x, e.agents[12].y) = (84., 33.);
        assert_eq!(read(&e), direct);
        e.agents[12].y = 5.;
        e.clock += SCAN_LIFE();
        assert_eq!(read(&e), direct);
    }

    #[test]
    fn only_an_open_release_past_a_press_starts_a_break() {
        let mut e = setup();
        for a in &mut e.agents[12..17] {
            (a.x, a.y) = (40., 34.);
        }
        (e.agents[17].x, e.agents[17].y) = (65., 34.);
        assert!(!e.just_won(0));
        assert!(!e.read_breakout(Some(6)));
        e.clock += 1.;
        e.set_possession(0);
        assert!(!e.read_breakout(None));
        assert!(e.read_breakout(Some(7)));
        (e.agents[18].x, e.agents[18].y) = (77., 34.);
        assert!(!e.read_breakout(Some(7)));
        e.agents[18].y = 5.;
        e.agents[7].x = 54.;
        assert!(!e.read_breakout(Some(7)));
        e.agents[7].x = 72.;
        e.clock += PRESS_MEMORY();
        assert!(!e.read_breakout(Some(7)));
    }

    #[test]
    fn a_recovered_defensive_line_stops_a_break_in_either_direction() {
        for team in [0, 1] {
            let mut e = setup();
            e.set_possession(team);
            let c = 11 * team + 6;
            let start = 11 * (1 - team);
            let x = |x: f32| if team == 0 { x } else { 105. - x };
            for a in &mut e.agents[start..start + 11] {
                (a.x, a.y) = (x(40.), 15.);
            }
            (e.agents[c].x, e.agents[c].y) = (x(54.), 34.);
            (e.agents[start + 1].x, e.agents[start + 1].y) = (x(55.), 34.);
            assert!(!e.read_breakout(Some(c)));
            e.agents[c].x = x(63.);
            assert!(e.read_breakout(Some(c)));
            e.agents[start + 2].x = x(90.);
            assert!(!e.read_breakout(Some(c)));
        }
    }

    #[test]
    fn possession_changes_and_restarts_clear_the_old_plan() {
        let mut e = setup();
        e.scan_pitch();
        e.runner[0] = Some((9, e.clock + 1.));
        e.support.push((7, e.pos(7)));
        e.set_possession(0);
        assert!(e.runner[0].is_some());
        e.set_possession(1);
        assert!(e.runner[0].is_none() && e.support.is_empty());
        e.set_possession(0);
        assert_eq!(e.link_value(6, 7, e.pos(7), 1., 0.), 0.);
        e.runner[0] = Some((9, e.clock + 1.));
        e.ball = Ball::Dead;
        e.set_possession(0);
        assert!(e.runner[0].is_none());
    }

    #[test]
    fn a_marked_forward_pulls_wide_without_stealing_the_link_or_cover() {
        let mut e = setup();
        e.sheets[0].instructions.advanced.rest_defence = 0;
        e.agents[9].slot.position = ST;
        e.agents[9].behaviour.stay_back = false;
        e.agents[9].behaviour.hold_up = false;
        e.agents[9].behaviour.weak_side = false;
        e.agents[9].behaviour.zone = None;
        e.support.push((7, (70., 25.)));
        assert!(e.channel_run(6, false).is_none());
        (e.agents[17].x, e.agents[17].y) = (85., 34.);
        let (r, spot) = e.channel_run(6, false).unwrap();
        assert_eq!(r, 9);
        assert!(spot.0 > 84. && (spot.1 - 34.).abs() >= OFFER_SPACE());
        e.agents[9].behaviour.stay_back = true;
        assert!(e.channel_run(6, true).is_none());
        e.agents[9].behaviour.stay_back = false;
        e.agents[17].y = 5.;
        e.sheets[0].instructions.on_win = OnWin::HoldShape;
        assert!(e.channel_run(6, true).is_none());
        e.sheets[0].instructions.on_win = OnWin::Counter;
        assert_eq!(e.channel_run(6, true).unwrap().0, 9);
    }

    /// A man has the ball out on the left at (70, 12), the full-back is six
    /// metres behind him and told to overlap, three men cover and one of
    /// theirs is up.
    fn flank() -> Engine {
        let mut e = setup();
        e.sheets[0].instructions.advanced.rest_defence = 0;
        let left = (0..11).find(|&i| e.agents[i].slot.position == LB).unwrap();
        for (n, i) in (1..11).filter(|&i| i != left && i != 6).enumerate() {
            (e.agents[i].x, e.agents[i].y) = if n < 3 { (45., 25. + 9. * n as f32) } else { (72., 40. + 3. * n as f32) };
        }
        let b = &mut e.agents[left].behaviour;
        (b.stay_back, b.weak_side, b.zone, b.max_x) = (false, false, None, 1.);
        (e.agents[left].x, e.agents[left].y) = (64., 12.);
        e.sheets[0].instructions.support_runs = crate::tactics::SupportRuns::OverlapBoth;
        (e.agents[6].x, e.agents[6].y, e.bx, e.by) = (70., 12., 70., 12.);
        for a in &mut e.agents[11..22] {
            (a.x, a.y) = (92., 45.);
        }
        (e.agents[21].x, e.agents[21].y) = (50., 40.);
        e
    }

    #[test]
    fn a_full_back_goes_past_the_man_on_the_ball_when_he_is_covered() {
        let mut e = flank();
        let left = (0..11).find(|&i| e.agents[i].slot.position == LB).unwrap();
        let (r, s) = e.overlap_run(6).unwrap();
        assert_eq!(r, left);
        assert!(s.0 > 74. && s.1 < 12., "outside him and beyond: {s:?}");
        // Told to stay he stays.
        e.agents[left].behaviour.stay_back = true;
        assert!(e.overlap_run(6).is_none());
        e.agents[left].behaviour.stay_back = false;
        // Nor does he leave his side outnumbered behind the ball.
        for i in 18..22 {
            (e.agents[i].x, e.agents[i].y) = (50., 40.);
        }
        assert!(e.overlap_run(6).is_none());
        // Already on his way he sees it through.
        e.overlap = Some((left, s));
        assert_eq!(e.overlap_run(6).unwrap().0, left);
        // The ball over on the other flank ends it.
        e.agents[6].y = 60.;
        assert!(e.overlap_run(6).is_none());
    }

    #[test]
    fn a_change_of_possession_calls_the_overlap_off() {
        let mut e = flank();
        e.overlap = e.overlap_run(6);
        assert!(e.overlap.is_some());
        e.set_possession(1);
        assert!(e.overlap.is_none());
    }

    #[test]
    fn reserve_the_runner_width_and_cover_and_offer_a_distinct_lane() {
        let mut e = setup();
        e.sheets[0].instructions.advanced.rest_defence = 0;
        e.agents[7].behaviour.stay_back = true;
        e.agents[9].behaviour.stay_back = false;
        e.agents[8].behaviour.stay_back = false;
        e.agents[8].behaviour.weak_side = true;
        e.agents[6].y = 30.;
        (e.agents[8].x, e.agents[8].y) = (64., 52.);
        e.runner[0] = Some((9, e.clock + 1.));
        assert_eq!(e.support_duties(6, &[(9., 7), (20., 9), (22., 8)]), [Duty::Cover, Duty::Stretch, Duty::Width]);
        assert!(!e.can_show(6, 7, (73., 30.), Duty::Cover));
        assert!(!e.can_show(6, 8, (64., 39.), Duty::Width));
        assert!(!e.can_show(6, 9, (72., 35.), Duty::Link));
        e.support.push((7, (55., 30.)));
        assert!(!e.can_show(6, 9, (47., 30.), Duty::Link));
        assert!(e.can_show(6, 9, (64., 21.), Duty::Link));
    }
}
