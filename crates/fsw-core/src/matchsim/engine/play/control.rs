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
    pub(crate) fn receive(&mut self, i: usize) {
        let a = &self.agents[i];
        let incoming = a.hx * self.bvy - a.hy * self.bvx;
        let left = if incoming.abs() > 1.8 { incoming > 0. } else { a.player.left_foot > a.player.right_foot };
        self.carry = Carry { first: true, incoming, left, wait: self.flight_ms.map_or(0., |ms| DT - ms as f32 * 0.001), ..Default::default() };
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
    pub(crate) fn roll_control(&mut self, i: usize, dt: f32, elapsed: f32) {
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
        let dx = target_x - self.bx;
        let dy = target_y - self.by;
        let distance = dx.hypot(dy);
        if !first && stationary && distance < 0.30 && self.bvx.hypot(self.bvy) < 1.2 {
            // Ball is already resting comfortably at his feet while he looks up:
            // glide gently with his body instead of kicking it back and forth.
            self.bvx = a.vx + dx / period.max(0.2) * 0.45;
            self.bvy = a.vy + dy / period.max(0.2) * 0.45;
        } else {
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
