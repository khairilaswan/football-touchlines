use super::*;

/// A knock ahead (`Control::Sprint`): seconds to his next touch, metres
/// ahead of him then, and how far any opponent must be from that spot.
const KNOCK_TIME: f32 = 0.42;
const KNOCK_LEAD: f32 = 0.95;
const KNOCK_ROOM: f32 = 2.5;

#[derive(Default)]
pub(crate) struct Carry {
    due: f32,
    wait: f32,
    first: bool,
    left: bool,
    incoming: f32,
    control: Option<Control>,
    pub(super) hands: bool,
}

impl Engine {
    pub(super) fn receive(&mut self, i: usize) {
        let a = &self.agents[i];
        let incoming = a.hx * self.bvy - a.hy * self.bvx;
        let left = if incoming.abs() > 1.8 { incoming > 0. } else { a.player.left_foot > a.player.right_foot };
        self.carry = Carry { first: true, incoming, left, wait: self.flight_ms.map_or(0., |ms| DT - ms as f32 * 0.001), ..Default::default() };
    }

    pub(super) fn receiving_on_weaker_side(&self, i: usize) -> bool {
        let p = &self.agents[i].player;
        if self.carry.left { p.left_foot < p.right_foot } else { p.right_foot < p.left_foot }
    }

    pub(super) fn carry_exposure(&self, i: usize) -> f32 {
        if self.carry.first {
            return 0.;
        }
        let open = ((dist(self.pos(i), self.ball_pos()) - 0.6) * 0.32).clamp(-0.08, 0.38);
        if matches!(self.carry.control, Some(Control::Shield | Control::Feint)) {
            open - 0.08
        } else {
            open
        }
    }

    // Between contacts the ball has its own momentum, even in possession.
    pub(super) fn roll_control(&mut self, i: usize, dt: f32, elapsed: f32) {
        if self.guard == Some(i) {
            return;
        }
        let skip = dt.min(self.carry.wait);
        self.carry.wait -= skip;
        let dt = dt - skip;
        if dt <= 1e-6 {
            return;
        }
        if self.carry.hands {
            let a = &self.agents[i];
            self.bx = a.x + a.hx * 0.25;
            self.by = a.y + a.hy * 0.25;
            self.bz += (1.04 - self.bz) * (dt * 10.).min(1.);
            return;
        }
        if self.carry.due <= 0. {
            // His next touch, checked as he gets to the ball. Within his
            // reach he plays it. A stride too long with nobody near, he
            // stretches for it and plays it when he gets there
            // (`chasing_touch`). If someone else is as close to it as he
            // is, it is a loose ball.
            let gap = dist(self.pos(i), self.ball_pos());
            if self.carry.first || gap <= TOUCH_REACH() {
                self.boot_touch(i, elapsed + skip);
            } else if self.contested(i, gap) {
                let b = self.body();
                self.loose_ball(None, (b.vx, b.vy, b.vz));
                return;
            }
        }
        let old = self.body();
        let mut b = old;
        b.step(dt, self.friction());
        self.set_body(b);
        self.carry.due -= dt;
        if self.crossed_line(old) {
            return;
        }
        // Knocked or deflected well clear of him between touches.
        let gap = dist(self.pos(i), self.ball_pos());
        if gap > 2.1 {
            self.loose_ball(None, (b.vx, b.vy, b.vz));
        }
    }

    /// Whether a carrier's ball, `gap` metres from him at his next touch,
    /// is closer to an opponent who can still play it than to him.
    fn contested(&self, i: usize, gap: f32) -> bool {
        let team = self.agents[i].team;
        let ball = self.ball_pos();
        self.agents.iter().any(|o| o.on_pitch && o.team != team && o.beaten_timer <= 0. && o.busy <= 0. && dist((o.x, o.y), ball) < gap)
    }

    /// Where a carrier runs between touches: his own ball, while his touch
    /// is overdue and it is a stride ahead of him.
    pub(super) fn chasing_touch(&self, i: usize) -> Option<(f32, f32, f32)> {
        if self.carry.first || self.carry.hands || self.carry.due > 0. || dist(self.pos(i), self.ball_pos()) <= TOUCH_REACH() {
            return None;
        }
        Some((self.bx + self.bvx * 0.1, self.by + self.bvy * 0.1, self.bvx.hypot(self.bvy)))
    }

    /// A heavy first touch is visible until the carrier regains control.
    pub(super) fn heavy_touch(&self) -> bool {
        self.carry.control == Some(Control::Heavy)
    }

    // Check where the ball will arrive naturally at the next stride.
    // Use the actual turf and substeps, without advancing the real ball.
    fn rolls_to_foot(&self, dx: f32, dy: f32, steps: usize, dt: f32) -> bool {
        let mut b = self.body();
        if b.airborne() {
            return false;
        }
        if b.stopped() {
            // A forward push, however small, must still start a new dribble.
            return dx == 0. && dy == 0.;
        }
        if dx * b.vx + dy * b.vy <= 0. {
            return false; // a stop or cut needs a real contact
        }
        let friction = self.friction();
        for _ in 0..steps {
            b.step(dt, friction);
        }
        dist((b.x, b.y), (self.bx + dx, self.by + dy)) <= FOOT_ROOM()
    }

    fn boot_touch(&mut self, i: usize, elapsed: f32) {
        let a = &self.agents[i];
        let (x, y) = (a.tx - a.x, a.ty - a.y);
        let d = x.hypot(y);
        let (ux, uy) = if d > 0.1 { (x / d, y / d) } else { (a.hx, a.hy) };
        let turn = a.hx * uy - a.hy * ux;
        let speed = a.vx.hypot(a.vy);
        let (mut nearest, mut side, mut blocks) = (3.6, 0., false);
        // Where a knock ahead would be waiting for him at his next touch,
        // and how close any opponent is to that spot.
        let knock = (a.x + a.vx * KNOCK_TIME + ux * KNOCK_LEAD, a.y + a.vy * KNOCK_TIME + uy * KNOCK_LEAD);
        let mut room = f32::MAX;
        for o in &self.agents {
            if !o.on_pitch || o.team == a.team || o.beaten_timer > 0. {
                continue;
            }
            room = room.min(dist((o.x, o.y), knock));
            let (dx, dy) = (o.x - a.x, o.y - a.y);
            let r = dx.hypot(dy);
            if r < nearest {
                nearest = r;
                side = ux * dy - uy * dx;
                blocks = ux * dx + uy * dy > 0.55 * r;
            }
        }
        let first = self.carry.first;
        let skill = if first { self.attr(i, |x| x.first_touch) } else { self.attr(i, |x| x.dribbling) };
        let prev = self.carry.control;
        use Control::*;
        let control = if first {
            if self.touch_loose > 0. {
                Heavy
            } else if self.carry.incoming.abs() > 3. && skill > 0.42 {
                Across
            } else {
                Cushion
            }
        } else if a.hx * ux + a.hy * uy < -0.22 && speed < 3.4 && nearest < 2.8 && prev != Some(Drag) {
            Drag
        } else if nearest < 1.8 && !blocks {
            Shield
        } else if nearest < 2.8 && blocks && self.attr(i, |x| x.flair) + skill > 1.14 && prev != Some(Feint) {
            Feint
        } else if turn.abs() > 0.62 && speed < 3.2 && nearest < 3. && prev != Some(Roll) {
            Roll
        } else if speed > 4.25 && nearest > 3.15 && room > KNOCK_ROOM && d > speed * KNOCK_TIME + KNOCK_LEAD {
            // Knocking it on only when he is running on past that spot and
            // nobody can get there first; otherwise he keeps it close.
            Sprint
        } else {
            Close
        };
        let moving = ((speed - 0.5) / 2.2).clamp(0.0, 1.0);
        let stationary = speed < 1.15 && d < 0.45;
        let left = if first {
            self.carry.left
        } else if matches!(control, Shield | Feint) {
            // Hysteresis deadband: avoid flipping the ball back and forth across
            // the body when a presser hovers directly in front of the carrier.
            if side.abs() > 0.25 { side > 0. } else { self.carry.left }
        } else if control == Sprint && prev == Some(Sprint) {
            // An open-field knock covers a full running stride. The other
            // foot takes the intervening step, not another touch.
            self.carry.left
        } else if stationary {
            // Standing/holding on the spot: keep the controlling foot steady
            // instead of tapping the ball left-and-right every quarter second.
            self.carry.left
        } else if turn.abs() > 0.32 {
            turn < 0.
        } else {
            !self.carry.left
        };
        let foot = if left { -1. } else { 1. };
        let surface = match control {
            Drag | Roll => Surface::Sole,
            Sprint => Surface::Instep,
            Shield | Feint => Surface::Outside,
            _ if turn * foot > 0.24 => Surface::Outside,
            _ => Surface::Inside,
        };
        let period = match control {
            Sprint => KNOCK_TIME,
            Heavy => 0.36,
            Shield => 0.32,
            Roll | Drag | Feint => 0.24,
            _ if stationary => 0.36,
            _ => 0.32 - skill * 0.085,
        };
        let lead = match control {
            Heavy => 1.18 + 0.45 * (1. - skill),
            Shield => 0.14 + 0.06 * moving,
            Sprint => 0.88 + 0.16 * (1. - skill),
            // Keep a boot-length of space even on a slow moving touch.
            // Shrinking it on every braking step puts the ball under him.
            Close if !stationary && moving < 1. => 0.18 + 0.20 + 0.12 * (1. - skill),
            Drag => 0.18 + 0.06 * moving,
            Feint => 0.22 + 0.10 * moving,
            _ => 0.18 + (0.20 + 0.12 * (1. - skill)) * moving,
        };
        let offset = foot
            * match control {
                Shield => 0.24,
                Roll | Feint => 0.24 * (0.4 + 0.6 * moving),
                Across => -0.22,
                _ => 0.07 + 0.05 * moving,
            };
        let travel = (a.tspeed - speed).clamp(-0.6, 0.8) * 0.35 * period * moving;
        let target_x = a.x + a.vx * period + ux * (lead + travel) - uy * offset;
        let target_y = a.y + a.vy * period + uy * (lead + travel) + ux * offset;
        let mut dx = target_x - self.bx;
        let mut dy = target_y - self.by;
        // Keep the established forward touch at running pace. Use the
        // close-footwork solve below walking/jogging pace or when the
        // old target would send the ball back against his stride.
        // A planted carrier can guard the ball with his body. Move it
        // only if it is exposed on the defender's side, still rolling,
        // or outside the space he controls. A real turn or sole drag
        // remains a deliberate move even with little forward speed.
        if stationary && matches!(control, Shield | Feint) {
            let lateral = (self.by - a.y) * ux - (self.bx - a.x) * uy;
            let exposed = control == Shield && lateral * foot < -FOOT_ROOM();
            if !exposed && self.body().stopped() && dist(self.pos(i), self.ball_pos()) < CONTROL_REACH() {
                self.carry.control = Some(if control == Shield { Shield } else { Close });
                return;
            }
        }
        if matches!(control, Shield | Feint) {
            let dt = DT / MOVEMENT_STEPS as f32;
            if self.rolls_to_foot(dx, dy, (period / dt).ceil() as usize, dt) {
                self.carry.control = Some(control);
                return;
            }
        }
        if control == Close && (moving < 1. || dx * a.vx + dy * a.vy < 0.) {
            // A short "look up" waypoint can already be behind his hips
            // while he is still braking. It isn't a request for a drag.
            // Play into the space the body will cover on this stride.
            // The carrier has already taken the first integration step.
            let dt = DT / MOVEMENT_STEPS as f32;
            let steps = (period / dt).ceil() as usize;
            let span = steps as f32 * dt;
            let (hx, hy) = if speed > 0.5 { (a.vx / speed, a.vy / speed) } else { (a.hx, a.hy) };
            let along = (self.bx - a.x) * hx + (self.by - a.y) * hy;
            let across = (self.by - a.y) * hx - (self.bx - a.x) * hy;
            let remaining = (x * hx + y * hy).max(0.);
            let stride = speed * (span - dt);
            // Even if he brakes to a stop beyond a short waypoint the
            // body still travels. Integrate a steady pace up to the spot,
            // then a linear deceleration for the rest of this stride.
            let step = if remaining < stride { remaining + (stride - remaining) * 0.5 } else { (stride + travel).max(0.) };
            // Keep the roll between his boots. Do not zigzag across the
            // midline just because the *next foot* alternates. A deliberate
            // cut still takes the ball into the turn.
            let forward = (step + lead - along).max(0.);
            let cut = if remaining > 0. { turn * lead } else { 0. };
            let wide = cut + (across - cut).clamp(-offset.abs(), offset.abs()) - across;
            (dx, dy) = (hx * forward - hy * wide, hy * forward + hx * wide);
            if stationary && (self.bx - a.x).hypot(self.by - a.y) < CONTROL_REACH() {
                // Cushion it to rest. The feet can move around a still ball.
                (dx, dy) = (0., 0.);
            }
            if self.rolls_to_foot(dx, dy, steps, dt) {
                // Recheck on the next substep, without swapping feet or
                // starting a recovery. No impulse, sound or replay kick.
                self.carry.control = Some(Close);
                return;
            }
            let distance = dx.hypot(dy);
            let friction = self.friction();
            // A very soft tap can come to rest before the next contact.
            let v = if distance < 0.5 * friction * span * span {
                (2. * friction * distance).sqrt()
            } else {
                (distance / span + friction * 0.5 * span).min(11.)
            };
            self.bvx = v * dx / distance.max(f32::EPSILON);
            self.bvy = v * dy / distance.max(f32::EPSILON);
        } else {
            let distance = dx.hypot(dy);
            let v = (distance / period + self.friction() * 0.5 * period).min(11.);
            self.bvx = v * dx / distance.max(0.01);
            self.bvy = v * dy / distance.max(0.01);
        }
        let v = self.bvx.hypot(self.bvy);
        self.carry = Carry { due: period, left, control: Some(control), ..Default::default() };
        if !self.record {
            return;
        }
        let frame = self.step / FRAME_EVERY;
        let mut m = Move::new(frame, i, MoveKind::Carry);
        m.early_ms = Some(((DT - elapsed) * 1000.).round().clamp(0., 99.) as u8);
        m.contact = Some(self.contact_position());
        m.control = Some(control);
        m.surface = Some(surface);
        m.left = Some(left);
        m.direction = Some(bearing(dx, dy));
        m.speed = Some(v.round() as u8);
        if first {
            if let Some(receive) =
                self.moves.iter_mut().rev().take_while(|old| old.frame == frame).find(|old| old.slot as usize == i && old.kind == MoveKind::Control)
            {
                *receive = Move { kind: MoveKind::Control, early_ms: receive.early_ms, contact: receive.contact, ..m };
                return;
            }
        }
        self.moves.push(m);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::matchsim::engine::tests::{conditions, with_bench};

    fn carrier() -> Engine {
        let mut e = Engine::new(with_bench(1), with_bench(2), conditions(11), true);
        e.restart = None;
        for o in &mut e.agents[11..22] {
            o.x = 90.;
        }
        let a = &mut e.agents[9];
        (a.x, a.y, a.tx, a.ty) = (35., 20., 37., 20.);
        (a.hx, a.hy, a.vx, a.vy, a.tspeed) = (1., 0., 1.4, 0., 2.);
        (e.bx, e.by) = (35.7, 20.);
        e.ball = Ball::Held(9);
        e
    }

    #[test]
    fn braking_past_a_waypoint_does_not_pull_the_ball_back() {
        let mut e = carrier();
        e.agents[9].tx = 34.8;
        e.bvx = 2.;
        e.boot_touch(9, 0.);
        assert_eq!(e.carry.control, Some(Control::Close));
        assert_eq!((e.bvx, e.bvy), (0., 0.));
        // He catches up and pushes it on, with no artificial sideways tap.
        e.agents[9].x += 0.5;
        e.agents[9].tx = 38.;
        e.boot_touch(9, 0.);
        assert!(e.bvx > 0.);
        assert_eq!(e.bvy, 0.);
    }

    #[test]
    fn a_short_step_leaves_space_for_the_boot() {
        let mut e = carrier();
        e.agents[9].tx = 35.1;
        e.agents[9].vx = 2.;
        e.bx = 35.4;
        e.boot_touch(9, 0.);
        let mut ball = e.body();
        for _ in 0..8 {
            ball.step(DT / 3., e.friction());
        }
        // The carrier takes another 30 cm while braking.
        assert!(ball.x > 35.3 + 0.25);
        assert!(ball.x < 35.3 + TOUCH_REACH());
    }

    #[test]
    fn a_forward_running_touch_still_uses_the_intended_cross_body_offset() {
        let mut e = carrier();
        e.agents[9].vx = 4.;
        e.agents[9].tspeed = 4.;
        e.boot_touch(9, 0.);
        assert_eq!(e.carry.control, Some(Control::Close));
        assert!(e.bvx > 0. && e.bvy < 0.);
    }

    #[test]
    fn guard_a_settled_ball_without_repeating_contacts() {
        for (x, y) in [(35., 21.), (37., 20.)] {
            let mut e = carrier();
            (e.agents[12].x, e.agents[12].y) = (x, y);
            let a = &mut e.agents[9];
            (a.tx, a.vx, a.tspeed) = (35., 0., 0.);
            (e.bx, e.by) = (35.14, 19.76);
            let first = e.ball_pos();
            for _ in 0..90 {
                e.roll_control(9, DT / 3., 0.);
                assert_eq!(e.ball_pos(), first);
            }
            assert!(e.moves.is_empty());
            // Opponent switches to the exposed side. A new touch protects it.
            e.agents[12].x = 35.;
            e.agents[12].y = 19.;
            e.roll_control(9, DT / 3., 0.);
            assert!(e.bvy > 0.);
            assert_eq!(e.moves.len(), 1);
        }
    }

    #[test]
    fn feet_can_change_without_moving_a_settled_ball() {
        let mut e = carrier();
        e.agents[9].tx = 35.;
        e.agents[9].vx = 0.;
        e.bx = 35.4;
        e.by = 20.1;
        for _ in 0..60 {
            e.roll_control(9, DT / 3., 0.);
            assert_eq!(e.ball_pos(), (35.4, 20.1));
        }
        assert!(e.moves.is_empty(), "standing over the ball is not a series of kicks");
        // The first new step is free to push the ball.
        e.agents[9].tx = 39.;
        e.agents[9].vx = 1.4;
        e.roll_control(9, DT / 3., 0.);
        assert_eq!(e.moves.len(), 1);
        assert!(e.bvx > 0.);
    }

    #[test]
    fn one_cushion_then_stillness_does_not_hide_the_stop() {
        let mut e = carrier();
        e.agents[9].tx = 35.;
        e.agents[9].vx = 0.;
        e.bvx = 1.8;
        for _ in 0..45 {
            e.roll_control(9, DT / 3., 0.);
        }
        assert_eq!(e.moves.len(), 1);
        assert_eq!(e.moves[0].control, Some(Control::Close));
        assert_eq!(e.ball_pos(), (35.7, 20.));
        assert!(e.body().stopped());
    }

    #[test]
    fn a_roll_can_meet_the_next_foot_without_another_impulse() {
        let mut e = carrier();
        e.bx = 35.4;
        e.bvx = 1.7;
        let dt = DT / MOVEMENT_STEPS as f32;
        let mut natural = e.body();
        natural.step(dt, e.friction());
        e.roll_control(9, dt, 0.);
        assert_eq!(e.body(), natural);
        assert!(e.moves.is_empty());
        assert!(!e.carry.left);
        // Cut diagonally into the space ahead on the next substep.
        // A waypoint level with the hips would instead trigger braking.
        e.agents[9].x += e.agents[9].vx * dt;
        e.agents[9].ty = 22.;
        e.roll_control(9, dt, 0.);
        assert_eq!(e.moves.len(), 1);
        assert!(e.bvy > 0.);
    }

    #[test]
    fn poor_touch_press_follows_the_touch_not_the_rating() {
        let mut e = carrier();
        e.sheets[1].instructions.advanced.trigger_poor_touch = true;
        e.sheets[1].instructions.engagement = 100;
        e.sheets[1].instructions.pressing = 60;
        for i in [20, 21] {
            (e.agents[i].x, e.agents[i].y) = (38., 20. + (i - 20) as f32 * 4.);
        }
        e.give_ball(9);
        e.boot_touch(9, 0.);
        e.plan_moves();
        assert_eq!(e.pressers.len(), 1);
        e.agents[9].player.attributes.first_touch = 98;
        e.give_ball(9);
        e.touch_loose = HEAVY_LOOSE();
        e.boot_touch(9, 0.);
        assert!(e.heavy_touch());
        e.plan_moves();
        assert_eq!(e.pressers.len(), 2);
        e.boot_touch(9, 0.);
        e.plan_moves();
        assert_eq!(e.pressers.len(), 1);
    }

    #[test]
    fn pressure_can_still_prompt_a_real_sole_drag() {
        let mut e = carrier();
        e.agents[9].tx = 32.;
        e.agents[12].x = 37.;
        e.agents[12].y = 20.;
        e.boot_touch(9, 0.);
        assert_eq!(e.carry.control, Some(Control::Drag));
        assert!(e.bvx < 0.);
    }
}
