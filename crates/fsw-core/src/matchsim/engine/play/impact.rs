use super::*;

pub(crate) struct NetFlight {
    body: BallBody,
    age: f32,
    sign: f32,
    struck: bool,
}

impl Engine {
    pub(super) fn apply_spin(&mut self, spin: physics::Spin) {
        self.bspin = spin;
        self.stamp_rotation();
        self.refresh_path();
    }
    pub(super) fn stamp_rotation(&mut self) {
        if !self.record {
            return;
        }
        if let Some(m) = self.moves.last_mut().filter(|m| m.frame == self.step / FRAME_EVERY && m.contact.is_some()) {
            m.spin = (self.bspin.omega != [0.; 3]).then(|| self.bspin.omega.map(|v| v.round() as i8));
        }
    }

    pub(super) fn impact(&mut self, kind: MoveKind, surface: Surface, speed: f32, spin: physics::Spin) {
        if !self.record {
            return;
        }
        let mut m = Move::new(self.step / FRAME_EVERY, self.last_touch.min(21), kind);
        m.early_ms = self.flight_ms;
        m.contact = Some(self.contact_position());
        m.surface = Some(surface);
        m.speed = Some(speed.round() as u8);
        m.spin = Some(spin.omega.map(|v| v.round() as i8));
        self.moves.push(m);
    }

    pub(super) fn block_rebound(&self, i: usize, mut ball: BallBody) -> (BallBody, Surface) {
        let a = &self.agents[i];
        let (region, bounce, grip, up) = if ball.z < 0.18 {
            (Surface::Toe, 1.22, 0.9, 0.18)
        } else if ball.z < 0.57 {
            (Surface::Shin, 1.08, 1., 0.06)
        } else if ball.z < 1. {
            (Surface::Thigh, 0.82, 0.77, 0.28)
        } else if ball.z < f32::from(a.player.height_cm) * 0.0087 {
            (Surface::Chest, 0.64, 0.73, -0.05)
        } else {
            (Surface::Head, 1.18, 0.92, 0.32)
        };
        let v = ball.speed().max(0.1);
        let (ux, uy) = (ball.vx / v, ball.vy / v);
        let side = ((ball.y - a.y) * ux - (ball.x - a.x) * uy).clamp(-0.9, 0.9);
        let sq = (1. - side * side).sqrt();
        ball.rebound([-sq * ux - side * uy, -sq * uy + side * ux, up], BLOCK_BOUNCE() * bounce, BLOCK_GRIP() * grip);
        ball.vz = ball.vz.max(-ball.z * 3.);
        (ball, region)
    }

    pub(super) fn hit_frame(&mut self, mut b: BallBody, gx: f32, y: f32, z: f32, post: bool) {
        let off = y - self.width() * 0.5;
        let radial = if post { off - off.signum() * GOAL_WIDTH * 0.5 } else { z - GOAL_HEIGHT };
        let nx = if gx == 0. { 1. } else { -1. } * (0.17_f32.powi(2) - radial * radial).max(0.).sqrt();
        let speed = b.speed3();
        b.rebound(if post { [nx, radial, 0.] } else { [nx, 0., radial] }, 0.68, 0.84);
        b.x = gx + nx;
        b.y = y + if post { radial * 0.55 } else { 0. };
        b.z = z + if post { 0. } else { radial * 0.55 };
        self.set_body(b);
        self.ball = Ball::Free;
        self.impact(MoveKind::Woodwork, if post { Surface::Post } else { Surface::Bar }, speed, b.spin);
    }

    // A goal settles the score immediately. Retain the flight separately
    // during the stoppage so net impacts cannot change the next restart.
    pub(super) fn start_net(&mut self, body: BallBody) {
        let sign = if body.x == 0. { -1. } else { 1. };
        self.net = Some(NetFlight { body, age: 0., sign, struck: false });
        self.advance_net(f32::from(self.flight_ms.unwrap_or(0)) * 0.001);
    }
    pub(super) fn net_step(&mut self) {
        for i in 0..3 {
            self.flight_ms = Some(((2 - i) * 100 / 3) as u8);
            self.advance_net(DT / 3.);
            if self.record && i < 2 {
                self.flight_samples[i] = Some(self.contact_position());
            }
        }
        self.flight_ms = None;
    }
    fn advance_net(&mut self, dt: f32) {
        let Some(mut net) = self.net.take() else {
            return;
        };
        let sign = net.sign;
        let goal = if sign < 0. { 0. } else { self.length() };
        let mid = self.width() * 0.5;
        let b = &mut net.body;
        let n = (dt * 120.).ceil() as usize;
        for step in 0..n {
            let h = dt / n as f32;
            net.age += h;
            b.step(h, 3.6);
            let back = 2.4 - 0.68 * (b.z / 2.47).clamp(0., 1.);
            let side = (b.y - mid).signum();
            let normal = if (b.x - goal) * sign >= back && b.vx * sign > 0. {
                b.x = goal + back * sign;
                [-sign, 0., -0.24]
            } else if (b.y - mid).abs() > 3.59 && b.vy * side > 0. {
                b.y = mid + 3.59 * side;
                [0., -side, 0.]
            } else if b.z > 2.36 && b.vz > 0. {
                b.z = 2.36;
                [0., 0., -1.]
            } else {
                continue;
            };
            let speed = b.speed3();
            b.rebound(normal, 0.22, 0.36);
            if !net.struck {
                net.struck = true;
                self.set_body(*b);
                let end = self.flight_ms;
                self.flight_ms = Some((end.unwrap_or(0) as f32 + 1000. * h * (n - step - 1) as f32).min(99.) as u8);
                self.impact(MoveKind::Net, Surface::Net, speed, b.spin);
                self.flight_ms = end;
            }
        }
        self.set_body(*b);
        if net.age < 2.5 && !b.stopped() {
            self.net = Some(net);
        }
    }
}
