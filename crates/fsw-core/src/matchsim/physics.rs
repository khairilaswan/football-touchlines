//! Ball physics for the match engine: flight with drag and gravity, bounces,
//! rolling friction, and the solvers that turn "put it there" into a kick.
//!
//! Everything here is plain arithmetic with no randomness, so the same kick
//! always flies the same way.

const G: f32 = 9.81;
crate::knobs! {
    KNOBS in "physics", group "match", section "Ball physics";
    /// Air drag: deceleration is `K_AIR * speed^2`.
    K_AIR: f32 = 0.009;
    /// Extra drag on a rolling ball, on top of the pitch friction.
    K_ROLL: f32 = 0.004;
    /// Share of vertical speed kept on a bounce.
    BOUNCE: f32 = 0.52;
    /// Share of horizontal speed kept on a bounce.
    SKID: f32 = 0.78;
}

/// Where the ball is and how it moves, in metres and metres per second.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct BallBody {
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub vx: f32,
    pub vy: f32,
    pub vz: f32,
    /// Lateral Magnus swerve acceleration (m/s² perpendicular to horizontal velocity).
    pub spin: f32,
}

/// A point of a predicted path: seconds from the start, and the position.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PathPoint {
    pub t: f32,
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

impl BallBody {
    pub fn at(x: f32, y: f32, z: f32) -> Self {
        BallBody { x, y, z, ..BallBody::default() }
    }

    /// Speed along the ground.
    pub fn speed(&self) -> f32 {
        (self.vx * self.vx + self.vy * self.vy).sqrt()
    }

    /// Speed in all three directions.
    pub fn speed3(&self) -> f32 {
        (self.vx * self.vx + self.vy * self.vy + self.vz * self.vz).sqrt()
    }

    pub fn airborne(&self) -> bool {
        self.z > 0.02 || self.vz > 0.3
    }

    pub fn stopped(&self) -> bool {
        !self.airborne() && self.speed() < 0.05
    }

    /// Moves the ball on by `dt` seconds. `friction` is the deceleration of
    /// a rolling ball on this pitch.
    pub fn step(&mut self, dt: f32, friction: f32) {
        if self.airborne() {
            let v = self.speed3();
            let drag = (1.0 - K_AIR() * v * dt).max(0.0);
            if self.spin.abs() > 0.001 {
                let vxy = self.speed();
                if vxy > 1.0 {
                    let nx = -self.vy / vxy;
                    let ny = self.vx / vxy;
                    self.vx += nx * self.spin * dt;
                    self.vy += ny * self.spin * dt;
                }
                self.spin *= (1.0 - 0.55 * dt).max(0.0);
            }
            self.vx *= drag;
            self.vy *= drag;
            self.vz = self.vz * drag - G * dt;
            self.x += self.vx * dt;
            self.y += self.vy * dt;
            self.z += self.vz * dt;
            if self.z <= 0.0 {
                self.z = 0.0;
                self.spin *= 0.35;
                if self.vz < -1.6 {
                    self.vz = -self.vz * BOUNCE();
                    self.vx *= SKID();
                    self.vy *= SKID();
                } else {
                    self.vz = 0.0;
                }
            }
            return;
        }
        self.z = 0.0;
        self.vz = 0.0;
        self.spin = 0.0;
        let v = self.speed();
        if v < 0.05 {
            self.vx = 0.0;
            self.vy = 0.0;
            return;
        }
        let slow = (friction + K_ROLL() * v * v) * dt;
        let keep = ((v - slow) / v).max(0.0);
        self.x += self.vx * dt * (0.5 + 0.5 * keep);
        self.y += self.vy * dt * (0.5 + 0.5 * keep);
        self.vx *= keep;
        self.vy *= keep;
    }

    /// The path over the next `horizon` seconds, one point every `every`.
    pub fn path(&self, friction: f32, horizon: f32, every: f32) -> Vec<PathPoint> {
        let mut b = *self;
        let mut out = Vec::with_capacity((horizon / every) as usize + 2);
        out.push(PathPoint { t: 0.0, x: b.x, y: b.y, z: b.z });
        let fine = 0.02;
        let per = (every / fine).round().max(1.0) as usize;
        let steps = (horizon / every).ceil() as usize;
        for k in 1..=steps {
            for _ in 0..per {
                b.step(fine, friction);
            }
            out.push(PathPoint { t: k as f32 * every, x: b.x, y: b.y, z: b.z });
            if b.stopped() {
                break;
            }
        }
        out
    }
}

/// The speed a ground pass needs so that it is still moving at `arrive`
/// metres per second after `distance` metres.
pub fn ground_speed(distance: f32, arrive: f32, friction: f32) -> f32 {
    let at_distance = |v0: f32| -> f32 {
        let (mut v, mut d) = (v0, 0.0f32);
        let dt = 0.02;
        while d < distance {
            v -= (friction + K_ROLL() * v * v) * dt;
            if v <= 0.0 {
                return 0.0;
            }
            d += v * dt;
        }
        v
    };
    let (mut lo, mut hi) = (arrive.max(1.0), 45.0f32);
    for _ in 0..14 {
        let mid = 0.5 * (lo + hi);
        if at_distance(mid) < arrive {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    hi
}

/// How far a ball kicked from the ground at `speed` and `elevation`
/// (radians) carries before it first lands.
fn carry(speed: f32, elevation: f32) -> f32 {
    let mut b = BallBody { x: 0.0, y: 0.0, z: 0.05, vx: speed * elevation.cos(), vy: 0.0, vz: speed * elevation.sin(), spin: 0.0 };
    let dt = 0.02;
    for _ in 0..500 {
        let v = b.speed3();
        let drag = (1.0 - K_AIR() * v * dt).max(0.0);
        b.vx *= drag;
        b.vz = b.vz * drag - G * dt;
        b.x += b.vx * dt;
        b.z += b.vz * dt;
        if b.z <= 0.0 {
            break;
        }
    }
    b.x
}

/// The speed a lofted kick at `elevation` (radians) needs to land
/// `distance` metres away.
pub fn loft_speed(distance: f32, elevation: f32) -> f32 {
    let (mut lo, mut hi) = (4.0f32, 46.0f32);
    for _ in 0..14 {
        let mid = 0.5 * (lo + hi);
        if carry(mid, elevation) < distance {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    0.5 * (lo + hi)
}

/// Height of a ball `distance` metres on, struck from height `z0` with
/// horizontal speed `speed` and vertical speed `vz` (no bounce: a ball that
/// comes down first is reported at ground level).
fn height_at(distance: f32, z0: f32, speed: f32, vz: f32) -> f32 {
    let (mut x, mut z, mut vx, mut vzz) = (0.0f32, z0, speed, vz);
    let dt = 0.01;
    for _ in 0..600 {
        let v = (vx * vx + vzz * vzz).sqrt();
        let drag = (1.0 - K_AIR() * v * dt).max(0.0);
        vx *= drag;
        vzz = vzz * drag - G * dt;
        x += vx * dt;
        z += vzz * dt;
        if x >= distance {
            return z.max(0.0);
        }
        if z <= 0.0 {
            // Skips along the ground from here.
            return 0.0;
        }
    }
    0.0
}

/// The vertical speed that takes a ball struck from height `z0` with
/// horizontal speed `speed` to height `z_target` after `distance` metres.
pub fn lift_for(distance: f32, z0: f32, speed: f32, z_target: f32) -> f32 {
    let (mut lo, mut hi) = (-6.0f32, 22.0f32);
    for _ in 0..16 {
        let mid = 0.5 * (lo + hi);
        if height_at(distance, z0, speed, mid) < z_target {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    0.5 * (lo + hi)
}

/// Height `distance` metres on for a struck ball; see [`lift_for`].
pub fn height_after(distance: f32, z0: f32, speed: f32, vz: f32) -> f32 {
    height_at(distance, z0, speed, vz)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_ground_pass_arrives_at_the_asked_speed() {
        for (d, arrive) in [(8.0, 6.0), (20.0, 9.0), (35.0, 7.0)] {
            let v0 = ground_speed(d, arrive, 2.0);
            let mut b = BallBody { vx: v0, ..BallBody::default() };
            while b.x < d && !b.stopped() {
                b.step(0.02, 2.0);
            }
            assert!((b.speed() - arrive).abs() < 0.6, "{d} m: left at {v0:.1}, arrived at {:.1}, wanted {arrive}", b.speed());
        }
    }

    #[test]
    fn a_lofted_ball_lands_where_asked_and_then_bounces() {
        for d in [18.0f32, 35.0, 55.0] {
            let e = 0.5f32;
            let v = loft_speed(d, e);
            let mut b = BallBody { z: 0.05, vx: v * e.cos(), vz: v * e.sin(), ..BallBody::default() };
            let mut top = 0.0f32;
            while b.z > 0.0 {
                b.step(0.02, 2.0);
                top = top.max(b.z);
            }
            assert!((b.x - d).abs() < 1.5, "aimed {d}, landed {:.1}", b.x);
            assert!(top > 1.5, "a lofted ball gets off the ground");
            assert!(b.vz > 0.0, "and bounces");
        }
    }

    #[test]
    fn a_shot_reaches_the_height_it_was_aimed_at() {
        let vz = lift_for(18.0, 0.1, 24.0, 1.4);
        assert!((height_after(18.0, 0.1, 24.0, vz) - 1.4).abs() < 0.1);
    }

    #[test]
    fn a_rolling_ball_stops() {
        let mut b = BallBody { vx: 12.0, ..BallBody::default() };
        let path = b.path(2.0, 12.0, 0.1);
        let last = path.last().unwrap();
        assert!(last.x > 15.0 && last.x < 40.0, "rolled {:.1} m", last.x);
        for _ in 0..1000 {
            b.step(0.02, 2.0);
        }
        assert!(b.stopped());
    }
}
