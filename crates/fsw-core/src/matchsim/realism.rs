//! How a match looked next to real football: the numbers a realism check
//! looks at, measured from a played match, and the bands real top-flight
//! football falls in.
//!
//! [`measure`] reads one full-engine match (it needs the replay and the
//! analysis). Reports add up with [`RealismReport::add`], so a series of
//! matches gives one report, and [`RealismReport::gates`] compares the
//! averages with the real-world bands. The Match lab, the `realism`
//! example and the gate tests all use this.
//!
//! The bands are real football. Never widen one, drop a gate or change a
//! measurement to make a gate pass; see `docs/match-engine/RULES.md`.

use super::{MatchOutcome, TeamSheet};
use crate::model::Position;
use serde::{Deserialize, Serialize};

/// Sums over one or more matches. Divide by `matches` (or use the helper
/// methods) for per-match figures.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct RealismReport {
    pub matches: f64,
    // ----- events and actions (both sides together) -----
    pub goals: f64,
    pub shots: f64,
    pub on_target: f64,
    pub xg: f64,
    pub passes: f64,
    pub passes_completed: f64,
    /// Passes started in a side's own, middle and final third.
    pub passes_by_third: [f64; 3],
    pub completed_by_third: [f64; 3],
    /// Passes of 32 m (35 yards) or more.
    pub long_balls: f64,
    pub long_balls_completed: f64,
    pub crosses: f64,
    pub corners: f64,
    pub fouls: f64,
    pub yellows: f64,
    pub reds: f64,
    pub offsides: f64,
    pub tackles: f64,
    pub interceptions: f64,
    /// Lost passes won without being cut out (headed, loose, blocked).
    pub recoveries: f64,
    pub clearances: f64,
    pub throw_ins: f64,
    pub goal_kicks: f64,
    /// Minutes with the ball in play, from the replay.
    pub live_minutes: f64,
    pub high_turnovers: f64,
    /// Spells on the ball (open play and restarts), both sides.
    pub possessions: f64,
    pub set_piece_goals: f64,
    pub penalty_goals: f64,
    pub headed_goals: f64,
    pub headed_shots: f64,
    // ----- movement, from the replay -----
    /// Minutes outfielders were on the pitch, summed over players.
    pub outfield_minutes: f64,
    /// Metres run by outfielders, in total and above 4.0, 5.5 and 7.0 m/s.
    pub distance_m: f64,
    pub hir_m: f64,
    pub hsr_m: f64,
    pub sprint_m: f64,
    /// High-speed running (above 5.5 m/s) in the first 15 minutes and the
    /// last 15 of normal time.
    pub hsr_first15_m: f64,
    pub hsr_last15_m: f64,
    /// Outfield player-frames while the ball was dead, and those standing still.
    pub dead_frames: f64,
    pub dead_still_frames: f64,
    /// Strikers' frames while defending with the ball in their own third,
    /// and those spent inside their own third.
    pub st_deep_frames: f64,
    pub st_own_third_frames: f64,
    /// Goalkeeper frames, and those more than 25 m from his own goal line.
    pub gk_frames: f64,
    pub gk_beyond25_frames: f64,
    /// Keeper frames with opponents on the ball within 30 m of his goal, and
    /// those with him more than 6 m off his line.
    pub gk_danger_frames: f64,
    pub gk_danger_off_frames: f64,
    /// Out-of-possession frames per side and the outfield block's size.
    pub block_frames: f64,
    pub block_length_m: f64,
    pub block_width_m: f64,
    /// Possession changes seen in the replay.
    pub replay_turnovers: f64,
    // ----- energy -----
    /// Full-90 outfielders, and the condition they lost.
    pub full90_outfielders: f64,
    pub condition_lost: f64,
}

/// One number against the band real football falls in.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Gate {
    pub name: String,
    pub value: f64,
    pub lo: f64,
    pub hi: f64,
    pub unit: String,
    /// Where the band comes from.
    pub source: String,
}

impl Gate {
    pub fn pass(&self) -> bool {
        self.value.is_finite() && self.value >= self.lo && self.value <= self.hi
    }
}

fn gate(name: &str, value: f64, lo: f64, hi: f64, unit: &str, source: &str) -> Gate {
    Gate { name: name.into(), value, lo, hi, unit: unit.into(), source: source.into() }
}

fn ratio(a: f64, b: f64) -> f64 {
    if b > 0.0 {
        a / b
    } else {
        f64::NAN
    }
}

const OPTA: &str = "Opta Premier League averages, 2023/24 to 2025/26";
const BARNES: &str = "Barnes et al. 2014, Premier League tracking (2012/13)";
const BRADLEY: &str = "Bradley et al. 2009, Premier League tracking";

impl RealismReport {
    /// Adds another report's sums to this one.
    pub fn add(&mut self, o: &RealismReport) {
        macro_rules! sum {
            ($($f:ident),*) => { $(self.$f += o.$f;)* };
        }
        sum!(
            matches,
            goals,
            shots,
            on_target,
            xg,
            passes,
            passes_completed,
            long_balls,
            long_balls_completed,
            crosses,
            corners,
            fouls,
            yellows,
            reds,
            offsides,
            tackles,
            interceptions,
            recoveries,
            clearances,
            throw_ins,
            goal_kicks,
            live_minutes,
            high_turnovers,
            possessions,
            set_piece_goals,
            penalty_goals,
            headed_goals,
            headed_shots,
            outfield_minutes,
            distance_m,
            hir_m,
            hsr_m,
            sprint_m,
            hsr_first15_m,
            hsr_last15_m,
            dead_frames,
            dead_still_frames,
            st_deep_frames,
            st_own_third_frames,
            gk_frames,
            gk_beyond25_frames,
            gk_danger_frames,
            gk_danger_off_frames,
            block_frames,
            block_length_m,
            block_width_m,
            replay_turnovers,
            full90_outfielders,
            condition_lost
        );
        for k in 0..3 {
            self.passes_by_third[k] += o.passes_by_third[k];
            self.completed_by_third[k] += o.completed_by_third[k];
        }
    }

    /// A per-match average of a sum.
    pub fn per_match(&self, v: f64) -> f64 {
        ratio(v, self.matches)
    }

    /// Outfielder-matches of 95 minutes (90 and stoppage time).
    fn outfield_matches(&self) -> f64 {
        self.outfield_minutes / 95.0
    }

    /// A movement sum per outfielder per 95-minute match, in metres.
    pub fn per_outfielder(&self, v: f64) -> f64 {
        ratio(v, self.outfield_matches())
    }

    /// Every number with its real-world band.
    pub fn gates(&self) -> Vec<Gate> {
        let pm = |v: f64| self.per_match(v);
        let po = |v: f64| self.per_outfielder(v);
        let mut g = vec![
            gate("Goals per match", pm(self.goals), 2.5, 3.3, "", OPTA),
            gate("Shots per match", pm(self.shots), 22.0, 29.0, "", OPTA),
            gate("Shots on target", 100.0 * ratio(self.on_target, self.shots), 30.0, 40.0, "%", OPTA),
            gate("Goals per shot", 100.0 * ratio(self.goals, self.shots), 9.0, 13.5, "%", OPTA),
            gate("Passes per match", pm(self.passes), 800.0, 1000.0, "", OPTA),
            gate("Pass completion", 100.0 * ratio(self.passes_completed, self.passes), 80.0, 86.0, "%", OPTA),
            gate("Completion from own third", 100.0 * ratio(self.completed_by_third[0], self.passes_by_third[0]), 88.0, 95.0, "%", OPTA),
            gate("Completion from middle third", 100.0 * ratio(self.completed_by_third[1], self.passes_by_third[1]), 80.0, 89.0, "%", OPTA),
            gate("Completion from final third", 100.0 * ratio(self.completed_by_third[2], self.passes_by_third[2]), 62.0, 76.0, "%", OPTA),
            gate("Long balls per match", pm(self.long_balls), 75.0, 125.0, "", OPTA),
            gate("Crosses per match", pm(self.crosses), 25.0, 45.0, "", OPTA),
            gate("Corners per match", pm(self.corners), 8.0, 13.0, "", OPTA),
            gate("Fouls per match", pm(self.fouls), 17.0, 26.0, "", OPTA),
            gate("Yellow cards per match", pm(self.yellows), 2.8, 5.0, "", OPTA),
            gate("Offsides per match", pm(self.offsides), 2.5, 5.5, "", OPTA),
            gate("Tackles per match", pm(self.tackles), 25.0, 45.0, "", OPTA),
            gate("High turnovers per match", pm(self.high_turnovers), 9.0, 20.0, "", OPTA),
            gate("Possessions per match", pm(self.possessions), 170.0, 240.0, "", OPTA),
            gate("Goals from set pieces", 100.0 * ratio(self.set_piece_goals, self.goals - self.penalty_goals), 18.0, 35.0, "%", OPTA),
            gate("Headed goals", 100.0 * ratio(self.headed_goals, self.goals), 10.0, 25.0, "%", OPTA),
            gate("Distance per outfielder", po(self.distance_m) / 1000.0, 9.8, 11.8, " km", BARNES),
            gate("Running above 14.4 km/h", po(self.hir_m) / 1000.0, 1.8, 3.1, " km", BRADLEY),
            gate("Running above 19.8 km/h", po(self.hsr_m), 700.0, 1300.0, " m", BARNES),
            gate("Sprinting above 25.2 km/h", po(self.sprint_m), 180.0, 450.0, " m", BARNES),
            gate("Late drop in fast running", 100.0 * (ratio(self.hsr_last15_m, self.hsr_first15_m) - 1.0), -32.0, -8.0, "%", BRADLEY),
            gate("Standing still while the ball is dead", 100.0 * ratio(self.dead_still_frames, self.dead_frames), 0.0, 40.0, "%", "Broadcast footage: players walk and jostle at restarts"),
            gate("Strikers in their own third when defending deep", 100.0 * ratio(self.st_own_third_frames, self.st_deep_frames), 0.0, 25.0, "%", "Tracking: most sides keep a forward up"),
            gate("Keeper more than 25 m out", 100.0 * ratio(self.gk_beyond25_frames, self.gk_frames), 0.0, 0.5, "%", "Tracking: keepers rarely leave the area"),
            gate("Keeper off his line under threat", 100.0 * ratio(self.gk_danger_off_frames, self.gk_danger_frames), 0.0, 12.0, "%", "Keepers hold within 6 m when the ball is near goal"),
            gate("Defending block length", ratio(self.block_length_m, self.block_frames), 26.0, 45.0, " m", "Tracking: settled blocks 30 to 40 m deep"),
            gate("Defending block width", ratio(self.block_width_m, self.block_frames), 32.0, 52.0, " m", "Tracking: settled blocks 35 to 48 m wide"),
        ];
        if self.full90_outfielders > 0.0 {
            g.push(gate("Condition lost over 90 minutes", ratio(self.condition_lost, self.full90_outfielders), 0.2, 0.38, "", "Game target: fit again in two to three days"));
        }
        g
    }
}

/// Measures one full-engine match. Without a replay only the event and
/// action numbers are filled in.
pub fn measure(o: &MatchOutcome, home: &TeamSheet, away: &TeamSheet) -> RealismReport {
    let mut r = RealismReport { matches: 1.0, ..Default::default() };
    for s in &o.stats {
        r.shots += f64::from(s.shots);
        r.on_target += f64::from(s.on_target);
        r.xg += f64::from(s.xg);
        r.passes += f64::from(s.passes);
        r.passes_completed += f64::from(s.passes_completed);
        r.corners += f64::from(s.corners);
        r.fouls += f64::from(s.fouls);
        r.yellows += f64::from(s.yellow);
        r.reds += f64::from(s.red);
        r.tackles += f64::from(s.tackles);
    }
    r.goals = f64::from(o.home_goals) + f64::from(o.away_goals);
    for n in &o.notes {
        match n.kind {
            crate::matchsim::engine::NoteKind::ThrowIn { .. } => r.throw_ins += 1.0,
            crate::matchsim::engine::NoteKind::GoalKick { .. } => r.goal_kicks += 1.0,
            _ => {}
        }
    }
    let (l, w) = o.replay.as_ref().map(|x| (x.pitch_length, x.pitch_width)).unwrap_or((105.0, 68.0));
    if let Some(an) = &o.analysis {
        for t in &an.teams {
            r.crosses += f64::from(t.crosses);
            r.offsides += f64::from(t.offsides);
            r.high_turnovers += f64::from(t.high_turnovers);
            r.possessions += f64::from(t.possessions);
        }
        for p in &an.passes {
            let k = if p.x0 < 1.0 / 3.0 {
                0
            } else if p.x0 < 2.0 / 3.0 {
                1
            } else {
                2
            };
            r.passes_by_third[k] += 1.0;
            if p.completed {
                r.completed_by_third[k] += 1.0;
            }
            let d = (((p.x1 - p.x0) * l).powi(2) + ((p.y1 - p.y0) * w).powi(2)).sqrt();
            if d >= 32.0 {
                r.long_balls += 1.0;
                if p.completed {
                    r.long_balls_completed += 1.0;
                }
            }
        }
        for a in &an.actions {
            match a.kind {
                crate::matchsim::analysis::ActionKind::Interception => r.interceptions += 1.0,
                crate::matchsim::analysis::ActionKind::Recovery => r.recoveries += 1.0,
                crate::matchsim::analysis::ActionKind::Clearance => r.clearances += 1.0,
                _ => {}
            }
        }
        for s in &an.shots {
            if s.header {
                r.headed_shots += 1.0;
            }
            if s.goal {
                if s.header {
                    r.headed_goals += 1.0;
                }
                if s.phase == crate::matchsim::analysis::Phase::Penalty {
                    r.penalty_goals += 1.0;
                } else if s.set_piece {
                    r.set_piece_goals += 1.0;
                }
            }
        }
    }
    let sheets = [home, away];
    for p in o.players.iter().filter(|p| p.minutes >= 90) {
        let sheet = sheets[usize::from(p.team.min(1))];
        let Some(mp) = sheet.starters.iter().find(|m| m.id == p.id) else { continue };
        if mp.natural_position == Position::GK {
            continue;
        }
        r.full90_outfielders += 1.0;
        r.condition_lost += f64::from((mp.condition - p.condition_after).max(0.0));
    }
    if let Some(rep) = &o.replay {
        movement(&mut r, rep, home, away);
    }
    r
}

/// The replay half of [`measure`].
fn movement(r: &mut RealismReport, rep: &super::Replay, home: &TeamSheet, away: &TeamSheet) {
    let (l, w) = (rep.pitch_length, rep.pitch_width);
    let fl = rep.frame_len.max(47);
    let fps = f64::from(rep.fps.max(1.0));
    let dt = 1.0 / fps;
    let pos: [Vec<Position>; 2] = [home.slots.iter().map(|s| s.position).collect(), away.slots.iter().map(|s| s.position).collect()];
    let position = |k: usize| -> Position { pos[k / 11].get(k % 11).copied().unwrap_or(Position::CM) };
    // Normal time ends 45 minutes into the second period.
    let second_start = rep.periods.get(1).map(|p| p.frame as usize);
    let n = rep.frames.len() / fl;
    let mut prev: Option<&[i16]> = None;
    let mut still_ball = 0u32;
    let mut poss: Option<usize> = None;
    for f_idx in 0..n {
        let f = &rep.frames[f_idx * fl..(f_idx + 1) * fl];
        let state = rep.ball_state.get(f_idx).copied();
        let ball = (f32::from(f[0]) / 10.0, f32::from(f[1]) / 10.0, f32::from(f[2]) / 10.0);
        let at = |k: usize| -> Option<(f32, f32)> {
            let (x, y) = (f[3 + 2 * k], f[4 + 2 * k]);
            if x < 0 && y < 0 {
                None
            } else {
                Some((f32::from(x) / 10.0, f32::from(y) / 10.0))
            }
        };
        // Minute of the match, for the first and last fifteen.
        let (first15, last15) = match second_start {
            Some(s) if f_idx >= s => {
                let m = (f_idx - s) as f64 / fps / 60.0;
                (false, (30.0..45.0).contains(&m))
            }
            _ => ((f_idx as f64 / fps / 60.0) < 15.0, false),
        };
        // The ball's state: dead, and which side has it.
        let dead = match state {
            Some(s) => s & 3 == 2,
            None => {
                if let Some(p) = prev {
                    if p[0] == f[0] && p[1] == f[1] && f[2] == 0 {
                        still_ball += 1;
                    } else {
                        still_ball = 0;
                    }
                }
                still_ball >= 10
            }
        };
        if !dead {
            r.live_minutes += 1.0 / fps / 60.0;
        }
        let side = match state {
            Some(s) if s & 3 != 2 => Some(usize::from((s >> 2) & 1)),
            Some(_) => poss,
            None => {
                let mut best = (1.2f32, None);
                if ball.2 < 1.0 {
                    for k in 0..22 {
                        if let Some(q) = at(k) {
                            let d = ((q.0 - ball.0).powi(2) + (q.1 - ball.1).powi(2)).sqrt();
                            if d < best.0 {
                                best = (d, Some(k / 11));
                            }
                        }
                    }
                }
                best.1.or(poss)
            }
        };
        if let (Some(a), Some(b)) = (poss, side) {
            if a != b {
                r.replay_turnovers += 1.0;
            }
        }
        poss = side;
        if let Some(p) = prev {
            for k in 0..22 {
                let (x0, y0, x1, y1) = (p[3 + 2 * k], p[4 + 2 * k], f[3 + 2 * k], f[4 + 2 * k]);
                if (x0 < 0 && y0 < 0) || (x1 < 0 && y1 < 0) {
                    continue;
                }
                let d = ((f64::from(x1) - f64::from(x0)).powi(2) + (f64::from(y1) - f64::from(y0)).powi(2)).sqrt() / 10.0;
                // A jump (a kick-off reset or a substitution) is not running.
                if d > 1.3 {
                    continue;
                }
                if position(k) == Position::GK {
                    continue;
                }
                let v = d * fps;
                r.outfield_minutes += dt / 60.0;
                r.distance_m += d;
                if v > 4.0 {
                    r.hir_m += d;
                }
                if v > 5.5 {
                    r.hsr_m += d;
                    if first15 {
                        r.hsr_first15_m += d;
                    } else if last15 {
                        r.hsr_last15_m += d;
                    }
                }
                if v > 7.0 {
                    r.sprint_m += d;
                }
                if dead {
                    r.dead_frames += 1.0;
                    if v < 0.3 {
                        r.dead_still_frames += 1.0;
                    }
                }
            }
        }
        prev = Some(f);
        if dead {
            continue;
        }
        let Some(att) = side else { continue };
        for team in 0..2 {
            let depth = |q: (f32, f32)| if team == 0 { q.0 } else { l - q.0 };
            let ball_depth = depth((ball.0, ball.1));
            let mut outfield: Vec<(Position, (f32, f32))> = Vec::with_capacity(10);
            for k in team * 11..team * 11 + 11 {
                let Some(q) = at(k) else { continue };
                let p = position(k);
                if p == Position::GK {
                    let d = depth(q);
                    r.gk_frames += 1.0;
                    if d > 25.0 {
                        r.gk_beyond25_frames += 1.0;
                    }
                    if att != team && ball_depth < 30.0 && (ball.1 - w / 2.0).abs() < 25.0 {
                        r.gk_danger_frames += 1.0;
                        if d > 6.0 {
                            r.gk_danger_off_frames += 1.0;
                        }
                    }
                } else {
                    outfield.push((p, q));
                }
            }
            if att == team || outfield.is_empty() {
                continue;
            }
            let (mut x0, mut x1, mut y0, mut y1) = (f32::MAX, f32::MIN, f32::MAX, f32::MIN);
            for &(_, q) in &outfield {
                let d = depth(q);
                x0 = x0.min(d);
                x1 = x1.max(d);
                y0 = y0.min(q.1);
                y1 = y1.max(q.1);
            }
            r.block_frames += 1.0;
            r.block_length_m += f64::from(x1 - x0);
            r.block_width_m += f64::from(y1 - y0);
            if ball_depth < l / 3.0 {
                for &(p, q) in &outfield {
                    if p == Position::ST {
                        r.st_deep_frames += 1.0;
                        if depth(q) < l / 3.0 {
                            r.st_own_third_frames += 1.0;
                        }
                    }
                }
            }
        }
    }
}

/// A gate table as text, one line a gate.
pub fn table(gates: &[Gate]) -> String {
    let mut s = String::new();
    for g in gates {
        let mark = if g.pass() { "ok  " } else { "MISS" };
        s.push_str(&format!("{mark} {:<48} {:>9.2}{:<3}  [{} to {}]\n", g.name, g.value, g.unit, g.lo, g.hi));
    }
    s
}
