//! The realism probe: how players move, measured from the replay frames as
//! a match plays (so it works live, at any speed, and over whole series).
//!
//! It reads only the public replay layout: per frame the ball's x, y and
//! height, then x and y for the 22 player slots (home 0 to 10, away 11 to
//! 21), all in decimetres, with a slot at (-1, -1) once its player has left
//! the pitch. Possession is the nearest player within 1.2 m of a low ball.

use serde::Serialize;

use crate::model::Position;

/// Frames the ball must stay still before play counts as stopped.
pub const DEAD_FRAMES: u32 = 10;

#[derive(Debug, Clone, Copy, Default)]
struct Acc {
    frames_with_ball: f64,
    gk_depth_ip: f64,
    gk_n_ip: f64,
    gk_depth_oop: f64,
    gk_n_oop: f64,
    gk_calm_n: f64,
    gk_out_box_calm: f64,
    gk_n: f64,
    gk_beyond25: f64,
    gk_danger_n: f64,
    gk_danger_off: f64,
    oop_n: f64,
    block_len: f64,
    block_wid: f64,
    line_height: f64,
    near5: f64,
    near10: f64,
    swarm: f64,
    st_oop_n: f64,
    st_own_third: f64,
    ip_n: f64,
    def_most_adv: f64,
    st_behind_cb: f64,
    team_len_ip: f64,
    team_wid_ip: f64,
    lost: f64,
    dist_outf: f64,
    dist_gk: f64,
    pf: f64,
    moving_frames: f64,
    fast55: f64,
    fast7: f64,
    dead_pf: f64,
    dead_still: f64,
    dead_speed: f64,
    runs: f64,
}

/// What the probe has measured so far, per team.
#[derive(Debug, Clone, Copy, Default, Serialize)]
pub struct ProbeTeam {
    /// Share of frames with this side on the ball (of frames anyone had it).
    pub possession_pct: f32,
    pub gk_depth_ip_m: f32,
    pub gk_depth_oop_m: f32,
    pub gk_beyond25_pct: f32,
    /// Keeper outside his box while the ball is more than 45 m from his goal.
    pub gk_out_box_calm_pct: f32,
    /// Keeper more than 6 m off his line while the opponent has the ball within 30 m of goal.
    pub gk_danger_off_pct: f32,
    /// Out of possession: the outfield block's length and width.
    pub block_length_m: f32,
    pub block_width_m: f32,
    /// Out of possession: how far the deepest outfielder stands from his own goal.
    pub line_height_m: f32,
    pub near5: f32,
    pub near10: f32,
    /// Out of possession: frames with four or more outfielders within 10 m of the ball.
    pub swarm_pct: f32,
    /// Strikers inside their own third while the opponent has the ball there.
    pub st_own_third_pct: f32,
    /// In possession: a defender is the most advanced outfielder.
    pub def_most_adv_pct: f32,
    /// In possession: a striker is behind the deepest centre-back.
    pub st_behind_cb_pct: f32,
    pub team_length_ip_m: f32,
    pub team_width_ip_m: f32,
    /// Times the side lost the ball.
    pub possession_lost: f32,
    /// Distance per outfield player, km (and the keeper's).
    pub distance_km: f32,
    pub gk_distance_km: f32,
    /// Share of outfield running above 5.5 m/s and above 7 m/s.
    pub high_speed_pct: f32,
    pub sprint_pct: f32,
    /// Outfield players standing still (under 0.3 m/s) while play is stopped.
    pub restart_still_pct: f32,
    pub restart_speed: f32,
    /// Forward runs by attackers of at least 1.5 s above 5 m/s.
    pub runs: f32,
}

/// Measures whole matches or matches in progress from their frames.
#[derive(Debug, Clone)]
pub struct Probe {
    l: f32,
    w: f32,
    fps: f32,
    frame_len: usize,
    /// Each slot's position, by team (refreshed when shapes change).
    positions: [[Position; 11]; 2],
    prev: Option<Vec<i16>>,
    poss: Option<usize>,
    still_ball: u32,
    run_len: [u32; 22],
    acc: [Acc; 2],
    frames: u64,
    dead: u64,
    changes: u64,
}

fn pct(n: f64, d: f64) -> f32 {
    if d > 0.0 {
        (n / d * 100.0) as f32
    } else {
        0.0
    }
}

fn avg(n: f64, d: f64) -> f32 {
    if d > 0.0 {
        (n / d) as f32
    } else {
        0.0
    }
}

impl Probe {
    pub fn new(pitch_length: f32, pitch_width: f32, fps: f32, frame_len: usize, positions: [[Position; 11]; 2]) -> Self {
        Probe {
            l: pitch_length,
            w: pitch_width,
            fps: if fps > 0.0 { fps } else { 10.0 },
            frame_len: frame_len.max(47),
            positions,
            prev: None,
            poss: None,
            still_ball: 0,
            run_len: [0; 22],
            acc: [Acc::default(); 2],
            frames: 0,
            dead: 0,
            changes: 0,
        }
    }

    /// New slot positions after a substitution or a change of shape.
    pub fn set_positions(&mut self, positions: [[Position; 11]; 2]) {
        self.positions = positions;
    }

    /// The side on the ball in the last frame read.
    pub fn possession(&self) -> Option<usize> {
        self.poss
    }

    /// Whether play is stopped (the ball has not moved for a second).
    pub fn dead_ball(&self) -> bool {
        self.still_ball >= DEAD_FRAMES
    }

    pub fn frames(&self) -> u64 {
        self.frames
    }

    /// Reads a run of frames.
    pub fn feed(&mut self, frames: &[i16]) {
        for f in frames.chunks_exact(self.frame_len) {
            self.frame(f);
        }
    }

    fn frame(&mut self, f: &[i16]) {
        let (l, w, fps) = (self.l, self.w, self.fps);
        self.frames += 1;
        let b = (f32::from(f[0]) / 10.0, f32::from(f[1]) / 10.0, f32::from(f[2]) / 10.0);
        let p = |k: usize| -> Option<(f32, f32)> {
            let (x, y) = (f[3 + 2 * k], f[4 + 2 * k]);
            if x < 0 && y < 0 {
                None
            } else {
                Some((f32::from(x) / 10.0, f32::from(y) / 10.0))
            }
        };
        if b.2 < 1.0 {
            let mut best = (9.0f32, usize::MAX);
            for k in 0..22 {
                if let Some(q) = p(k) {
                    let d = ((q.0 - b.0).powi(2) + (q.1 - b.1).powi(2)).sqrt();
                    if d < best.0 {
                        best = (d, k);
                    }
                }
            }
            if best.0 < 1.2 {
                let t = best.1 / 11;
                if let Some(old) = self.poss.filter(|x| *x != t) {
                    self.changes += 1;
                    self.acc[old].lost += 1.0;
                }
                self.poss = Some(t);
            }
        }
        if let Some(pv) = self.prev.take() {
            if pv[0] == f[0] && pv[1] == f[1] && f[2] == 0 {
                self.still_ball += 1;
            } else {
                self.still_ball = 0;
            }
            let dead = self.still_ball >= DEAD_FRAMES;
            if dead {
                self.dead += 1;
            }
            let mut moving = [false; 2];
            for k in 0..22 {
                let (x0, y0, x1, y1) = (pv[3 + 2 * k], pv[4 + 2 * k], f[3 + 2 * k], f[4 + 2 * k]);
                if x0 < 0 && y0 < 0 || x1 < 0 && y1 < 0 {
                    continue;
                }
                let d = (f32::from(x1 - x0).powi(2) + f32::from(y1 - y0).powi(2)).sqrt() / 10.0;
                if d > 2.0 {
                    continue;
                }
                let team = k / 11;
                let a = &mut self.acc[team];
                if k % 11 == 0 {
                    a.dist_gk += f64::from(d);
                    continue;
                }
                moving[team] = true;
                a.dist_outf += f64::from(d);
                a.pf += 1.0;
                let v = d * fps;
                if v > 5.5 {
                    a.fast55 += 1.0;
                }
                if v > 7.0 {
                    a.fast7 += 1.0;
                }
                if dead {
                    a.dead_pf += 1.0;
                    a.dead_speed += f64::from(v);
                    if v < 0.3 {
                        a.dead_still += 1.0;
                    }
                }
                let fwd = if team == 0 { f32::from(x1 - x0) } else { f32::from(x0 - x1) } / 10.0 * fps;
                let attacker = matches!(self.positions[team][k % 11], Position::ST | Position::LW | Position::RW | Position::AM);
                if !dead && attacker && self.poss == Some(team) && fwd > 5.0 {
                    self.run_len[k] += 1;
                } else {
                    if self.run_len[k] >= 15 {
                        a.runs += 1.0;
                    }
                    self.run_len[k] = 0;
                }
            }
            for (t, m) in moving.iter().enumerate() {
                if *m {
                    self.acc[t].moving_frames += 1.0;
                }
            }
        }
        self.prev = Some(f.to_vec());
        let Some(att) = self.poss else { return };
        self.acc[att].frames_with_ball += 1.0;
        for team in 0..2 {
            let depth = |q: (f32, f32)| if team == 0 { q.0 } else { l - q.0 };
            let ball_depth = depth((b.0, b.1));
            let pos = self.positions[team];
            let a = &mut self.acc[team];
            if let Some(g) = p(team * 11) {
                let d = depth(g);
                a.gk_n += 1.0;
                if att == team {
                    a.gk_depth_ip += f64::from(d);
                    a.gk_n_ip += 1.0;
                } else {
                    a.gk_depth_oop += f64::from(d);
                    a.gk_n_oop += 1.0;
                }
                if ball_depth > 45.0 {
                    a.gk_calm_n += 1.0;
                    if d > 16.5 || (g.1 - w / 2.0).abs() > 20.15 {
                        a.gk_out_box_calm += 1.0;
                    }
                }
                if d > 25.0 {
                    a.gk_beyond25 += 1.0;
                }
                if att != team && ball_depth < 30.0 {
                    a.gk_danger_n += 1.0;
                    if d > 6.0 {
                        a.gk_danger_off += 1.0;
                    }
                }
            }
            let outf: Vec<(usize, (f32, f32))> = (1..11).filter_map(|k| p(team * 11 + k).map(|q| (k, q))).collect();
            if outf.is_empty() {
                continue;
            }
            let (mut x0, mut x1, mut y0, mut y1) = (f32::MAX, f32::MIN, f32::MAX, f32::MIN);
            for &(_, q) in &outf {
                let d = depth(q);
                x0 = x0.min(d);
                x1 = x1.max(d);
                y0 = y0.min(q.1);
                y1 = y1.max(q.1);
            }
            if att != team {
                a.oop_n += 1.0;
                a.block_len += f64::from(x1 - x0);
                a.block_wid += f64::from(y1 - y0);
                a.line_height += f64::from(x0);
                let near = |r: f32| outf.iter().filter(|(_, q)| ((q.0 - b.0).powi(2) + (q.1 - b.1).powi(2)).sqrt() < r).count();
                a.near5 += near(5.0) as f64;
                let n10 = near(10.0);
                a.near10 += n10 as f64;
                if n10 >= 4 {
                    a.swarm += 1.0;
                }
                if ball_depth < 35.0 {
                    for &(k, q) in &outf {
                        if pos[k] == Position::ST {
                            a.st_oop_n += 1.0;
                            if depth(q) < 35.0 {
                                a.st_own_third += 1.0;
                            }
                        }
                    }
                }
            } else {
                a.ip_n += 1.0;
                a.team_len_ip += f64::from(x1 - x0);
                a.team_wid_ip += f64::from(y1 - y0);
                if let Some(most) = outf.iter().max_by(|a, b| depth(a.1).total_cmp(&depth(b.1))) {
                    if matches!(pos[most.0], Position::CB | Position::LB | Position::RB) {
                        a.def_most_adv += 1.0;
                    }
                }
                let deepest_cb = outf.iter().filter(|(k, _)| pos[*k] == Position::CB).map(|(_, q)| depth(*q)).fold(f32::MAX, f32::min);
                if outf.iter().any(|(k, q)| pos[*k] == Position::ST && depth(*q) < deepest_cb) {
                    a.st_behind_cb += 1.0;
                }
            }
        }
    }

    /// Share of frames with the ball in play.
    pub fn ball_in_play_pct(&self) -> f32 {
        pct((self.frames - self.dead) as f64, self.frames as f64)
    }

    pub fn possession_changes(&self) -> u64 {
        self.changes
    }

    /// The measurements so far.
    pub fn team(&self, t: usize) -> ProbeTeam {
        let a = &self.acc[t];
        let with_ball = self.acc[0].frames_with_ball + self.acc[1].frames_with_ball;
        // Outfield players on the pitch on average while anyone moved.
        let outfielders = if a.moving_frames > 0.0 { a.pf / a.moving_frames } else { 10.0 };
        ProbeTeam {
            possession_pct: pct(a.frames_with_ball, with_ball),
            gk_depth_ip_m: avg(a.gk_depth_ip, a.gk_n_ip),
            gk_depth_oop_m: avg(a.gk_depth_oop, a.gk_n_oop),
            gk_beyond25_pct: pct(a.gk_beyond25, a.gk_n),
            gk_out_box_calm_pct: pct(a.gk_out_box_calm, a.gk_calm_n),
            gk_danger_off_pct: pct(a.gk_danger_off, a.gk_danger_n),
            block_length_m: avg(a.block_len, a.oop_n),
            block_width_m: avg(a.block_wid, a.oop_n),
            line_height_m: avg(a.line_height, a.oop_n),
            near5: avg(a.near5, a.oop_n),
            near10: avg(a.near10, a.oop_n),
            swarm_pct: pct(a.swarm, a.oop_n),
            st_own_third_pct: pct(a.st_own_third, a.st_oop_n),
            def_most_adv_pct: pct(a.def_most_adv, a.ip_n),
            st_behind_cb_pct: pct(a.st_behind_cb, a.ip_n),
            team_length_ip_m: avg(a.team_len_ip, a.ip_n),
            team_width_ip_m: avg(a.team_wid_ip, a.ip_n),
            possession_lost: a.lost as f32,
            distance_km: if outfielders > 0.0 { (a.dist_outf / outfielders / 1000.0) as f32 } else { 0.0 },
            gk_distance_km: (a.dist_gk / 1000.0) as f32,
            high_speed_pct: pct(a.fast55, a.pf),
            sprint_pct: pct(a.fast7, a.pf),
            restart_still_pct: pct(a.dead_still, a.dead_pf),
            restart_speed: avg(a.dead_speed, a.dead_pf),
            runs: a.runs as f32,
        }
    }
}
