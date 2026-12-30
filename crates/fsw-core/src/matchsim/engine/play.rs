//! Play itself: the ball as a moving object, touches, kicks, saves,
//! restarts, and how the players run.
//!
//! Nothing here decides an outcome in advance. A pass is a kick with an
//! error; whether it arrives depends on who gets to the ball. A shot is a
//! kick at a spot in the goal; whether it goes in depends on where it
//! flies, who is in the way and whether the keeper reaches it.
//!
//! Before you change anything here, read `docs/match-engine/RULES.md`
//! (no nerfs or hidden dampers, no fixed multipliers on decisions, no dice
//! actions, measure with the realism gates, never push to main).

use super::*;
mod control;
mod impact;
pub(crate) use control::Carry;
pub(crate) use impact::NetFlight;

// Align every solve to the three player samples. Limit travel to about
// 25 cm per step, subject to a ceiling of 240 steps per second.
fn flight_steps(speed: f32, shot: bool) -> usize {
    let per_third = (speed * DT / (3.0 * 0.25)).ceil() as usize;
    3 * per_third.clamp(if shot { 4 } else { 2 }, 8)
}

fn swept_distance(start: (f32, f32), end: (f32, f32)) -> f32 {
    let (dx, dy) = (end.0 - start.0, end.1 - start.1);
    let t = (-(start.0 * dx + start.1 * dy) / (dx * dx + dy * dy).max(1e-10)).clamp(0.0, 1.0);
    ((start.0 + t * dx).powi(2) + (start.1 + t * dy).powi(2)).sqrt()
}

crate::knobs! {
    PITCH in "engine.pitch", group "match", section "Ball physics";
    /// How quickly a rolling ball slows (m/s per second) on a dry, wet and snowy pitch.
    ROLL_DRY: f32 = 2.0;
    /// Rolling ball slowdown on a wet pitch.
    ROLL_RAIN: f32 = 1.5;
    /// Rolling ball slowdown in snow.
    ROLL_SNOW: f32 = 3.0;
}
use crate::model::PlayerTrait;

/// How a defender in a duel goes for the ball.
#[derive(Clone, Copy, PartialEq)]
enum Challenge {
    /// He commits: he takes it, fouls, or can be left behind.
    Tackle,
    /// A toe at the ball from his feet.
    Poke,
    /// Shoulder to shoulder.
    Shoulder,
}

crate::knobs! {
    TACKLING in "engine.tackle", group "match", section "Tackling";
    /// Metres a jockeying defender holds off the man on the ball, until he
    /// picks his moment to go in.
    CONTAIN: f32 = 1.4;
    /// The chance of coming away with the ball a defender in a duel with
    /// the carrier wants to see before he goes in, with nothing else to
    /// weigh (he also counts the chance of giving away a foul, as well as
    /// he reads the game).
    COMMIT_BAR: f32 = 0.62;
    /// How much a duel is misread, at worst (a sure reader of the game
    /// barely misreads it): the spread of his error on the chance.
    COMMIT_MISREAD: f32 = 0.2;
    /// How much a rash defender lowers what he wants to see, per point of
    /// aggression above 0.5 (a calm one raises it).
    COMMIT_RASH: f32 = 0.3;
    /// The same for a side told to press, per point above 0.5.
    COMMIT_PRESS: f32 = 0.15;
    /// How much more he wants to see as the last man (and 0.7 of it in his own box).
    COMMIT_CARE: f32 = 0.12;
    /// How much less he wants to see with a team-mate covering behind him.
    COMMIT_COVER: f32 = 0.08;
    /// Metres within which a team-mate goal-side of him covers him.
    COVER_REACH: f32 = 7.0;
    /// How much less he wants to see when the man is getting past him.
    COMMIT_PAST: f32 = 0.25;
    /// How much less he wants to see for each second he has jockeyed.
    COMMIT_PATIENCE: f32 = 0.06;
    /// How much a side's or player's tackling instructions and habits move
    /// what he wants to see, per unit of their log.
    COMMIT_LEAN: f32 = 0.3;
    /// How much a man changing direction with the ball shows it (added to
    /// how loose it is on him, for a full turn).
    COMMIT_TURN: f32 = 0.3;
    /// How much less often a tackle wins the ball for each metre further
    /// than arm's length (1 m) the tackler has to stretch.
    COMMIT_REACH: f32 = 0.2;
    /// How much of what makes him readier or warier of a full tackle (cover,
    /// his own box, the last man, a man getting past) counts for a light
    /// challenge, a toe poke or a shoulder: he stays on his feet, so he gives
    /// up less if it fails.
    LIGHT_STAKE: f32 = 0.4;
    /// How much less he wants to see before a light challenge for what the
    /// man could do from there (`threat`): it costs little, and letting him
    /// play near goal costs a lot.
    LIGHT_DANGER: f32 = 2.0;
    /// How many times more a foul by a light challenge weighs with him in his
    /// own box, where it is a penalty.
    LIGHT_PENALTY: f32 = 3.0;
    /// Metres from him to the ball he can get a toe to.
    POKE_REACH: f32 = 1.5;
    /// The chance a toe poke gets the ball away from an equal, with it no
    /// nearer to him than the man is.
    POKE_WIN: f32 = 0.3;
    /// How much more for each metre the ball is on his side of the man (and
    /// less for each metre it is behind the man's body).
    POKE_SHOWN: f32 = 0.3;
    /// The chance he wants to see before he pokes at it.
    POKE_BAR: f32 = 0.56;
    /// How often a poke is a foul, against a full tackle.
    POKE_FOUL: f32 = 0.25;
    /// Seconds before he can go again after he misses one.
    POKE_AGAIN: f32 = 0.7;
    /// Metres between two men in a shoulder challenge.
    SHOULDER_REACH: f32 = 1.0;
    /// The chance of knocking an equal off the ball.
    SHOULDER_WIN: f32 = 0.3;
    /// The chance he wants to see before he puts his shoulder in.
    SHOULDER_BAR: f32 = 0.45;
    /// How often a shoulder challenge is a foul, against a full tackle.
    SHOULDER_FOUL: f32 = 0.4;
    /// Seconds before he can go again after a shoulder challenge.
    SHOULDER_AGAIN: f32 = 1.0;
    /// How much likelier a challenge from behind is a foul than one
    /// front-on; one from the side is in between.
    FOUL_BEHIND: f32 = 2.4;
}

crate::knobs! {
    KNOBS in "engine.play", group "match", section "Ball contact and reach";
    /// How close the ball must come for a player expecting it to play it.
    CONTROL_REACH: f32 = 1.0;
    /// How far ahead of a carrier his own ball can be when his next touch
    /// is due and he still plays it; further and it has run away from him.
    TOUCH_REACH: f32 = 1.15;
    /// Metres of adjustment a boot can make at a close-control contact
    /// without redirecting a ball already rolling towards it.
    FOOT_ROOM: f32 = 0.07;
    /// Easy jogging pace off the ball, in metres per second.
    JOG_SPEED: f32 = 3.0;
    /// Walking pace, for getting into place while the ball is dead.
    WALK_SPEED: f32 = 1.0;
    /// Seconds an off-ball player gives himself to reach his spot in the
    /// shape when the ball is at his feet; he has longer the further away
    /// the ball is (SHAPE_BALL_PACE), so far from it he jogs across.
    SHAPE_TIME: f32 = 0.8;
    /// Metres a second the play can come towards him (a pass on its way):
    /// the ball 30 m away gives him 2 s more to get into place.
    SHAPE_BALL_PACE: f32 = 8.0;
    /// How far a player who has seen the ball coming but is not going for
    /// it puts a foot out (near his own goal he goes for everything).
    AWARE_REACH: f32 = 0.75;
    /// Seconds a player needs to get a foot to a ball at full stretch with
    /// it right on him; a ball half a stretch away takes 0.5 of it more,
    /// and an agile player is quicker (x 1.25 - 0.5 agility). A ball that
    /// comes at him gives him all the time it is in reach; one fizzing
    /// across him at a stretch is past before his foot is there.
    FOOT_TIME: f32 = 0.2;
    /// Seconds of the job a player has already done when he has read the
    /// ball's line in time: his foot is on its way before it arrives.
    FOOT_READ: f32 = 0.1;
    /// Seconds after he picks the ball up that an average reader of the
    /// game (x 1.3 - 0.6 anticipation) takes to read its line.
    READ_TIME: f32 = 0.5;
    /// Metres the best reader of the game leans off his spot in the shape
    /// towards the lane of the most dangerous pass near him (positioning
    /// 35 or less: none).
    LANE_LEAN: f32 = 3.0;
    /// A ball this close simply hits the player.
    BODY_REACH: f32 = 0.45;
    /// Above this height the ball is played with the head.
    HEAD_LOW: f32 = 1.25;
    /// A ball in the air between this height and `HEAD_LOW` that a player
    /// can't get a foot to, near goal, can be met with a diving header.
    DIVE_LOW: f32 = 0.3;
    /// How much further (metres) a brave player reaches by diving full
    /// length than standing.
    DIVE_REACH: f32 = 1.3;
    /// Seconds a diver spends on the ground getting back up.
    DIVE_DOWN: f32 = 1.1;
    /// Distance opponents keep from a free kick or corner.
    TEN_YARDS: f32 = 9.15;
}

/// The longest ball in the air, in metres, whose way a passer can picture;
/// longer ones are read as this.
const LOFT_MAX: usize = 80;

/// How close to the line from the carrier to goal (cosine of the angle off
/// it) a team-mate has to be to count as cover behind the presser.
const PRESS_BEHIND: f32 = 0.7;

/// Ways round him a player looks at for his first touch.
const SETTLE_WAYS: usize = 16;
/// Metres a second squared the man on the ball slows down at as he gets to
/// his spot, which is seldom where he means to stop. Everyone else pulls up
/// as hard as he can change his speed (`legs`).
const BRAKING: f32 = 7.0;

/// The angle (radians) a ball of `d` metres is clipped up at.
fn loft_elevation(d: f32) -> f32 {
    if d > 42.0 {
        0.6
    } else if d > 28.0 {
        0.45
    } else {
        0.4
    }
}

impl Engine {
    // ----- small helpers ------------------------------------------------------

    pub(super) fn body(&self) -> BallBody {
        BallBody { x: self.bx, y: self.by, z: self.bz, vx: self.bvx, vy: self.bvy, vz: self.bvz, spin: self.bspin }
    }

    fn set_body(&mut self, b: BallBody) {
        self.bx = b.x;
        self.by = b.y;
        self.bz = b.z;
        self.bvx = b.vx;
        self.bvy = b.vy;
        self.bvz = b.vz;
        self.bspin = b.spin;
    }

    fn stop_ball(&mut self) {
        self.bvx = 0.0;
        self.bvy = 0.0;
        self.bvz = 0.0;
        self.bspin = Default::default();
    }

    /// Deceleration of a rolling ball on today's pitch.
    fn friction(&self) -> f32 {
        let base = match self.cond.weather {
            Weather::Rain => ROLL_RAIN(),
            Weather::Snow => ROLL_SNOW(),
            _ => ROLL_DRY(),
        };
        base * (1.0 + PITCH_ROLL() * self.pitch_gap()).max(0.7)
    }

    pub(super) fn has(&self, i: usize, t: PlayerTrait) -> bool {
        self.agents[i].traits & (1 << t as u32) != 0
    }

    /// A newer attribute, or an older one when a save does not have it.
    pub(super) fn attr_or(&self, i: usize, f: impl Fn(&Attributes) -> u8, fallback: impl Fn(&Attributes) -> u8) -> f32 {
        if f(&self.agents[i].player.attributes) == 0 {
            self.attr(i, fallback)
        } else {
            self.attr(i, f)
        }
    }

    pub(super) fn anticipation(&self, i: usize) -> f32 {
        self.attr_or(i, |a| a.anticipation, |a| a.positioning)
    }

    /// How hard a defender makes it to take the ball in front of him: a
    /// good marker is tight at the right moment and gets a foot in, a poor
    /// one stands off or is a step late. 1 for a typical marker.
    pub(super) fn marker_grip(&self, o: usize) -> f32 {
        0.3 + self.attr(o, |a| a.marking)
    }

    /// The weight of opponents on a man receiving the ball within
    /// `radius`, each counted by how well he marks.
    pub(super) fn marked_pressure(&self, i: usize, radius: f32) -> f32 {
        let team = self.agents[i].team;
        let p = self.pos(i);
        self.on_pitch(1 - team)
            .into_iter()
            .map(|o| {
                let d = dist(self.pos(o), p);
                if d < radius {
                    (1.0 - d / radius) * self.marker_grip(o)
                } else {
                    0.0
                }
            })
            .sum()
    }

    /// A keeper who talks to his defence has them on a ball played into
    /// the last 30 m sooner: they hear "away" or "man on" instead of
    /// waiting to see it. A factor on the reaction time of `j`.
    pub(super) fn organised(&self, team: usize, j: usize, target: (f32, f32)) -> f32 {
        if dist(target, self.goal_centre(1 - team)) > 30.0 {
            return 1.0;
        }
        let Some(k) = self.keeper(team).filter(|&k| k != j) else { return 1.0 };
        let comm = self.attr_or(k, |a| a.communication, |a| a.leadership);
        (1.0 - 0.35 * (comm - 0.62)).clamp(0.75, 1.2)
    }

    /// Seconds before a defender reacts to a ball the other side has just
    /// played. Anticipation sees it coming; positioning means he is already
    /// half-turned the right way, so a well-placed man is on it sooner.
    pub(super) fn react_delay(&self, i: usize) -> f32 {
        let pos = self.attr(i, |a| a.positioning);
        (0.2 + 0.4 * (1.0 - self.anticipation(i)) + 0.25 * (0.72 - pos)).max(0.06)
    }

    /// The x of the goal a team defends.
    fn own_goal_x(&self, team: usize) -> f32 {
        self.attack_goal_x(1 - team)
    }

    /// Whether a point is inside the penalty area `team` defends.
    pub(super) fn in_box(&self, team: usize, p: (f32, f32)) -> bool {
        (p.0 - self.own_goal_x(team)).abs() < 16.5 && (p.1 - self.width() / 2.0).abs() < 20.15
    }

    fn keeper_in_box(&self, i: usize) -> bool {
        self.agents[i].slot.position == GK && self.in_box(self.agents[i].team, self.pos(i))
    }

    /// Where play is, for positioning: the ball, or the spot of the restart
    /// being waited for.
    pub(super) fn ref_point(&self) -> (f32, f32) {
        match (&self.ball, &self.restart) {
            (Ball::Dead, Some(r)) => r.spot,
            _ => (self.bx, self.by),
        }
    }

    /// Where a ball the other side has crossed or lofted towards `k`'s goal
    /// will come down to be played, once he has read its flight: he sets
    /// himself for the header or the volley there, not for where the ball
    /// happens to be in the air. He reads it a few tenths of a second after
    /// it is struck, a good keeper sooner.
    pub(super) fn keeper_read(&self, k: usize) -> Option<(f32, f32)> {
        let team = self.agents[k].team;
        let kick = self.kick;
        if self.ball != Ball::Free || kick.team == team || !(kick.kind == KickKind::Cross || kick.air == 1) {
            return None;
        }
        let read = (0.45 - 0.25 * self.attr(k, |a| a.gk_positioning)).max(0.1);
        let w = ((self.clock - kick.at) / read).clamp(0.0, 1.0);
        if w <= 0.0 {
            return None;
        }
        let own = self.goal_centre(1 - team);
        let now = self.clock - self.path_at;
        let ahead: Vec<&PathPoint> = self.path.iter().filter(|p| p.t >= now).collect();
        // Where it drops to head height, else (a low cross) where it comes
        // nearest his goal.
        let down = ahead.windows(2).find(|w| w[1].z < w[0].z && w[1].z <= 2.6 && dist((w[1].x, w[1].y), own) < 24.0).map(|w| w[1]);
        let p = down.or_else(|| {
            ahead.iter().copied().filter(|p| p.z <= 2.6 && dist((p.x, p.y), own) < 24.0).min_by(|a, b| dist((a.x, a.y), own).total_cmp(&dist((b.x, b.y), own)))
        })?;
        Some((self.bx + (p.x - self.bx) * w, self.by + (p.y - self.by) * w))
    }

    fn refresh_path(&mut self) {
        self.path = self.body().path(self.friction(), 6.0, 0.1);
        self.path_at = self.clock;
    }

    /// Everyone notices the ball has gone somewhere new after `delay`.
    fn wake(&mut self, delay: f32) {
        let at = self.clock + delay;
        for a in &mut self.agents {
            a.react_at = at;
        }
        self.chasers.clear();
        self.plan_now = true;
    }

    fn head_reach(&self, i: usize) -> f32 {
        1.95 + 0.55 * self.phys_attr(i, |a| a.jumping) + (f32::from(self.agents[i].player.height_cm) - 180.0) * 0.008
    }

    // ----- kick-offs and restarts ------------------------------------------------

    fn kickoff_spot(&self, i: usize) -> (f32, f32) {
        let a = &self.agents[i];
        let fx = (a.slot.x * 0.5).min(0.48);
        (self.to_x(a.team, fx), self.y_for(a.team, a.slot.y))
    }

    pub(super) fn reset_shape(&mut self) {
        for i in 0..self.agents.len() {
            let p = self.kickoff_spot(i);
            let a = &mut self.agents[i];
            a.x = p.0;
            a.y = p.1;
            a.vx = 0.0;
            a.vy = 0.0;
            a.tx = p.0;
            a.ty = p.1;
            a.tspeed = 0.0;
            a.want_burst = false;
            a.overdrafting = false;
            a.busy = 0.0;
            a.dive = None;
        }
    }

    /// The start of a period: both sides are already lined up.
    pub(super) fn kickoff(&mut self, team: usize) {
        self.reset_shape();
        let centre = (self.length() / 2.0, self.width() / 2.0);
        self.bx = centre.0;
        self.by = centre.1;
        self.bz = 0.0;
        let taker = self.on_pitch(team).into_iter().max_by(|&a, &b| self.agents[a].slot.x.total_cmp(&self.agents[b].slot.x));
        self.begin_restart(RestartKind::KickOff, team, centre, taker, 1.5);
        if let Some(r) = self.restart.as_mut() {
            r.ball_at = 0.0;
        }
        self.place_for_restart();
        // The taker and a partner stand over the ball.
        for i in 0..self.agents.len() {
            if let Some(Some(p)) = self.spots.get(i).copied() {
                let a = &mut self.agents[i];
                a.x = p.0;
                a.y = p.1;
            }
        }
    }

    /// Stops play for a restart by `team` at `spot`, taken no sooner than
    /// `delay` seconds from now and once the taker is there.
    fn begin_restart(&mut self, kind: RestartKind, team: usize, spot: (f32, f32), taker: Option<usize>, delay: f32) {
        if let Some(t) = self.taint.take() {
            // The attack is over: an assistant who held his flag raises it
            // now, and the restart becomes a free kick for offside.
            if t.held && t.team == team && kind != RestartKind::KickOff && self.agents[t.player].on_pitch {
                self.call_offside(t.team, t.player, t.spot, t.line_x, t.pass_frame);
                return;
            }
        }
        self.settle_shot(ShotEnd::Off);
        self.settle_kick(None);
        let spot = (spot.0.clamp(0.3, self.length() - 0.3), spot.1.clamp(0.3, self.width() - 0.3));
        let taker = taker.filter(|&t| self.agents[t].on_pitch && self.agents[t].team == team).or_else(|| self.nearest(team, spot, None));
        let Some(taker) = taker else {
            // Nobody to take it: play on from the spot.
            self.bx = spot.0;
            self.by = spot.1;
            self.loose_ball(None, (0.0, 0.0, 0.0));
            return;
        };
        self.ball = Ball::Dead;
        self.net = None;
        self.stop_ball();
        self.bz = 0.0;
        self.guard = None;
        self.dead_ball = false;
        self.throw = false;
        self.headed_kick = false;
        self.restart_taker = None;
        self.claim = None;
        self.chasers.clear();
        self.dribble_target = None;
        self.set_piece = None;
        self.goal_kick = false;
        if self.possession_team != team || kind == RestartKind::KickOff {
            self.an.teams[team].possessions += 1;
        }
        self.set_possession(team);
        for a in &mut self.agents {
            a.dive = None;
        }
        let mut wait = delay;
        if kind != RestartKind::KickOff {
            let (ahead, behind) = (self.goals[team] > self.goals[1 - team], self.goals[team] < self.goals[1 - team]);
            if self.instr(team).time_wasting && ahead {
                wait *= 1.0 + 0.4 * self.waste(team);
            } else if behind && self.clock > 70.0 * 60.0 {
                wait *= 0.7;
            }
            // A taker told to waste time takes his time over it when the
            // side has something to hold on to.
            if self.beh(taker).time_waste && !behind && self.clock > 45.0 * 60.0 {
                wait *= 1.3;
            }
        }
        let right = self.y_frac(team, spot.1) > 0.5;
        self.restart = Some(Restart {
            kind,
            team,
            spot,
            taker,
            ready_at: self.clock + wait,
            deadline: self.clock + wait + 15.0,
            ball_at: self.clock + (wait * 0.4).clamp(1.0, 3.0),
            right,
            routine: None,
            option: None,
        });
        self.spots = vec![None; self.agents.len()];
        self.sp_marks = vec![None; self.agents.len()];
        self.plan_now = true;
    }

    /// Where everyone goes while waiting for the restart.
    fn place_for_restart(&mut self) {
        let Some(mut r) = self.restart.clone() else { return };
        let (team, spot, t) = (r.team, r.spot, r.taker);
        let def = 1 - team;
        let dir = if team == 0 { 1.0 } else { -1.0 };
        let (l, w) = (self.length(), self.width());
        let gx = self.attack_goal_x(team);
        let goal = self.goal_centre(team);
        let mut spots: Vec<Option<(f32, f32)>> = vec![None; self.agents.len()];
        let mut up: Vec<usize> = Vec::new();
        match r.kind {
            RestartKind::KickOff => {
                for i in 0..self.agents.len() {
                    if !self.agents[i].on_pitch {
                        continue;
                    }
                    let mut p = self.kickoff_spot(i);
                    if self.agents[i].team != team {
                        let d = dist(p, spot);
                        if d < 10.0 {
                            p.0 += dir * (10.5 - d);
                        }
                    }
                    spots[i] = Some(p);
                }
                if let Some(m) = self.nearest(team, spot, Some(t)) {
                    spots[m] = Some((spot.0 - dir * 1.5, spot.1 + 4.0));
                    r.option = Some(m);
                }
            }
            RestartKind::Corner | RestartKind::FreeKickCross | RestartKind::LongThrow => {
                // Attackers and defenders crowd the box; the defenders may
                // leave a forward or two up for the counter.
                let box_x = if gx > 0.0 { l - 8.0 } else { 8.0 };
                up = self.on_pitch(def).into_iter().filter(|&i| self.agents[i].slot.position != GK).collect();
                up.sort_by(|&a, &b| self.agents[b].slot.x.total_cmp(&self.agents[a].slot.x));
                up.truncate(usize::from(self.sheets[def].set_pieces.corner_forwards.min(2)));
                for i in self.on_pitch(team).into_iter().chain(self.on_pitch(def)) {
                    let a = &self.agents[i];
                    if i == t || a.slot.position == GK || up.contains(&i) {
                        continue;
                    }
                    let tall = matches!(a.slot.position, CB | ST | DM);
                    if tall || a.team != team {
                        let jx = self.rng.uniform(-5.0, 5.0) as f32;
                        let jy = self.rng.uniform(-9.0, 9.0) as f32;
                        spots[i] = Some(((box_x + jx).clamp(1.0, l - 1.0), w / 2.0 + jy));
                    }
                }
                // Trailing by one goal in the dying minutes: the goalkeeper sprints up for the corner!
                if r.kind == RestartKind::Corner && self.clock >= 87.0 * 60.0 && self.goals[team] + 1 == self.goals[def] {
                    if let Some(gk) = self.keeper(team) {
                        spots[gk] = Some(((box_x - dir * 1.5).clamp(2.0, l - 2.0), w / 2.0 + self.rng.uniform(-3.0, 3.0) as f32));
                        let gk_id = self.agents[gk].player.id;
                        self.push_note(team, NoteKind::KeeperUp { keeper: gk_id });
                    }
                }
                // How the defenders set up: on zones in front of goal, on the
                // attackers themselves, or some of each.
                let marking = match r.kind {
                    RestartKind::Corner => self.sheets[def].set_pieces.corner_marking,
                    RestartKind::FreeKickCross => self.sheets[def].set_pieces.free_kick_marking,
                    _ => Marking::Mixed,
                };
                const ZONES: [(f32, f32); 10] =
                    [(1.0, -3.4), (1.0, 3.4), (5.5, 0.0), (5.5, -3.2), (5.5, 3.2), (5.5, -6.4), (5.5, 6.4), (9.0, -3.0), (9.0, 3.0), (12.0, 0.0)];
                let runner_ids: Vec<usize> = self.on_pitch(team).into_iter().filter(|&i| spots[i].is_some()).collect();
                let runners: Vec<(f32, f32)> = runner_ids.iter().filter_map(|&i| spots[i]).collect();
                let mut sp_marks = vec![None; self.agents.len()];
                let markers: Vec<usize> =
                    self.on_pitch(def).into_iter().filter(|&i| self.agents[i].slot.position != GK && !up.contains(&i) && spots[i].is_some()).collect();
                let mut taken = vec![false; runners.len()];
                for (n, &i) in markers.iter().enumerate() {
                    let zonal = match marking {
                        Marking::Zonal => true,
                        Marking::Man => false,
                        Marking::Mixed => n % 2 == 0,
                    };
                    let free = (0..runners.len()).find(|&k| !taken[k]);
                    match free.filter(|_| !zonal) {
                        Some(k) => {
                            taken[k] = true;
                            let (rx, ry) = runners[k];
                            let d = dist((rx, ry), (gx, w / 2.0)).max(0.1);
                            spots[i] = Some((rx + (gx - rx) / d * 0.9, ry + (w / 2.0 - ry) / d * 0.9));
                            sp_marks[i] = Some(runner_ids[k]);
                        }
                        None => {
                            let (depth, off) = ZONES[n % ZONES.len()];
                            spots[i] = Some((gx - dir * depth, w / 2.0 + off));
                        }
                    }
                }
                for &i in &up {
                    spots[i] = Some((l / 2.0 - dir * 4.0, self.agents[i].y));
                }
                self.sp_marks = sp_marks;
            }
            RestartKind::Penalty => {
                let edge = gx - dir * 17.5;
                for i in 0..self.agents.len() {
                    if !self.agents[i].on_pitch || i == t {
                        continue;
                    }
                    if self.agents[i].slot.position == GK {
                        if self.agents[i].team == def {
                            spots[i] = Some((gx, w / 2.0));
                        }
                        continue;
                    }
                    let mut p = self.pos(i);
                    if (p.0 - edge) * dir > 0.0 {
                        p.0 = edge - dir * self.rng.uniform(0.0, 3.0) as f32;
                    }
                    if dist(p, spot) < 9.6 {
                        let side = if p.1 >= spot.1 { 1.0 } else { -1.0 };
                        p.1 = spot.1 + side * 9.8;
                    }
                    spots[i] = Some(p);
                }
            }
            RestartKind::ThrowIn | RestartKind::ShortThrow => {
                // The throwing side offers three angles: a short pocket, a run
                // down the line and a safe ball back.
                let inward = if spot.1 < w / 2.0 { 1.0 } else { -1.0 };
                let mut att: Vec<usize> = self
                    .on_pitch(team)
                    .into_iter()
                    .filter(|&i| i != t && self.agents[i].slot.position != GK)
                    .collect();
                att.sort_by(|&a, &b| dist(self.pos(a), spot).total_cmp(&dist(self.pos(b), spot)));
                let opt_coords = [
                    ((spot.0 + dir * 3.5).clamp(1.5, l - 1.5), (spot.1 + inward * 5.2).clamp(2.0, w - 2.0)),
                    ((spot.0 + dir * 10.5).clamp(1.5, l - 1.5), (spot.1 + inward * 2.4).clamp(2.0, w - 2.0)),
                    ((spot.0 - dir * 5.5).clamp(1.5, l - 1.5), (spot.1 + inward * 6.2).clamp(2.0, w - 2.0)),
                ];
                for (k, &i) in att.iter().take(3).enumerate() {
                    spots[i] = Some(opt_coords[k]);
                    if k == 0 {
                        r.option = Some(i);
                    }
                }
                // The defending side defends it as it defends in open play
                // with the ball at the spot: each man near the throw picks up
                // a man (see `assign_marks`), the line holds its depth and
                // the rest keep their places in the shape.
                if let Some(gk) = self.keeper(def) {
                    let gk_y = (w / 2.0 + (spot.1 - w / 2.0).clamp(-3.5, 3.5) * 0.35).clamp(w / 2.0 - 2.2, w / 2.0 + 2.2);
                    spots[gk] = Some((self.to_x(def, 0.045), gk_y));
                }
            }
            RestartKind::GoalKick => {
                // Attacking build-up: split CBs beside the box, push FBs wide,
                // form a midfield triangle and stretch the opposition with forwards.
                let mut att_def: Vec<usize> = Vec::new();
                let mut att_mid: Vec<usize> = Vec::new();
                let mut att_fwd: Vec<usize> = Vec::new();
                for i in self.on_pitch(team) {
                    if i == t || self.agents[i].slot.position == GK {
                        continue;
                    }
                    match self.agents[i].slot.position {
                        CB | LB | RB => att_def.push(i),
                        DM | CM | AM => att_mid.push(i),
                        _ => att_fwd.push(i),
                    }
                }
                let mut cbs: Vec<usize> = att_def.iter().copied().filter(|&i| self.agents[i].slot.position == CB).collect();
                let fbs: Vec<usize> = att_def.iter().copied().filter(|&i| self.agents[i].slot.position != CB).collect();
                cbs.sort_by(|&a, &b| self.y_for(team, self.agents[a].slot.y).total_cmp(&self.y_for(team, self.agents[b].slot.y)));
                let cn = cbs.len();
                for (k, &i) in cbs.iter().enumerate() {
                    let frac = if cn <= 1 { 0.0 } else { k as f32 / (cn - 1) as f32 - 0.5 };
                    spots[i] = Some((self.to_x(team, 0.125), (w / 2.0 + frac * 22.0).clamp(8.0, w - 8.0)));
                }
                for i in fbs {
                    let sy = self.y_for(team, self.agents[i].slot.y);
                    let wide_y = if sy < w / 2.0 { 6.5 } else { w - 6.5 };
                    spots[i] = Some((self.to_x(team, 0.27), wide_y));
                }
                att_mid.sort_by(|&a, &b| self.y_for(team, self.agents[a].slot.y).total_cmp(&self.y_for(team, self.agents[b].slot.y)));
                let mn = att_mid.len();
                for (k, &i) in att_mid.iter().enumerate() {
                    let frac = if mn <= 1 { 0.0 } else { k as f32 / (mn - 1) as f32 - 0.5 };
                    let depth = if self.agents[i].slot.position == DM { 0.23 } else { 0.36 };
                    spots[i] = Some((self.to_x(team, depth), (w / 2.0 + frac * 30.0).clamp(7.0, w - 7.0)));
                }
                att_fwd.sort_by(|&a, &b| self.y_for(team, self.agents[a].slot.y).total_cmp(&self.y_for(team, self.agents[b].slot.y)));
                let fn_ = att_fwd.len();
                for (k, &i) in att_fwd.iter().enumerate() {
                    let frac = if fn_ <= 1 { 0.0 } else { k as f32 / (fn_ - 1) as f32 - 0.5 };
                    spots[i] = Some((self.to_x(team, 0.55), (w / 2.0 + frac * 32.0).clamp(7.0, w - 7.0)));
                }
                // The defending side takes up its open-play shape with the
                // ball at the spot, as high as its line and engagement say,
                // and picks up the men in front of it; nobody comes into the
                // area until the ball is played.
                if let Some(gk) = self.keeper(def) {
                    spots[gk] = Some((self.to_x(def, 0.05), w / 2.0));
                }
            }
            RestartKind::FreeKick | RestartKind::FreeKickShot | RestartKind::FreeKickShort => {
                // Leave 1 forward upfield for the counter on dangerous free kicks;
                // the wall, far-post GK shift, and horizontal offside/block line
                // are placed right after the wall selection below.
                if dist(spot, goal) < 34.0 {
                    up = self.on_pitch(def).into_iter().filter(|&i| self.agents[i].slot.position != GK).collect();
                    up.sort_by(|&a, &b| self.agents[b].slot.x.total_cmp(&self.agents[a].slot.x));
                    up.truncate(1);
                    for &i in &up {
                        spots[i] = Some((self.to_x(def, 0.54), w / 2.0));
                    }
                }
            }
        }
        // The routine's jobs, and the short option.
        let routine = match r.kind {
            RestartKind::Corner => self.sheets[team].set_pieces.routine(RoutineKind::Corner, r.right).cloned(),
            RestartKind::ShortThrow | RestartKind::LongThrow => self.sheets[team].set_pieces.routine(RoutineKind::ThrowIn, r.right).cloned(),
            RestartKind::FreeKickShort | RestartKind::FreeKickCross | RestartKind::FreeKickShot => {
                self.sheets[team].set_pieces.routine(RoutineKind::FreeKick, r.right).cloned()
            }
            _ => None,
        };
        if let Some(rt) = &routine {
            if r.kind != RestartKind::FreeKickShot {
                for i in self.on_pitch(team) {
                    if i == t || self.agents[i].slot.position == GK {
                        continue;
                    }
                    if let Some(j) = rt.job(self.agents[i].k) {
                        let y = if r.right { j.y } else { 1.0 - j.y };
                        spots[i] = Some((self.to_x(team, j.x), self.y_for(team, y)));
                    }
                }
            }
            let short = match r.kind {
                RestartKind::Corner => rt.delivery == Delivery::Short,
                RestartKind::ShortThrow | RestartKind::FreeKickShort => true,
                _ => false,
            };
            if short {
                let option = self
                    .on_pitch(team)
                    .into_iter()
                    .find(|&i| i != t && rt.job(self.agents[i].k).is_some_and(|j| j.task == Task::ShortOption))
                    .or_else(|| self.nearest(team, spot, Some(t)));
                if let Some(o) = option.filter(|&o| o != t) {
                    let inward = if spot.1 < w / 2.0 { 1.0 } else { -1.0 };
                    let p = match r.kind {
                        RestartKind::Corner => (spot.0 - dir * 4.0, spot.1 + inward * 9.0),
                        RestartKind::ShortThrow => (spot.0 + dir * 2.0, spot.1 + inward * 5.0),
                        _ => (spot.0 + dir * 2.0, spot.1 + inward * 6.0),
                    };
                    spots[o] = Some((p.0.clamp(1.0, l - 1.0), p.1.clamp(1.0, w - 1.0)));
                    r.option = Some(o);
                }
            }
        }
        r.routine = routine;
        // A wall against free kicks within range of goal, with the keeper
        // on the far side; further out, a man ten yards off the ball.
        let d_goal = dist(spot, goal);
        let is_fk = matches!(
            r.kind,
            RestartKind::FreeKick | RestartKind::FreeKickShot | RestartKind::FreeKickCross | RestartKind::FreeKickShort
        );
        if is_fk && d_goal < 34.0 {
            let n = match (self.sheets[def].set_pieces.wall, r.kind) {
                (0, RestartKind::FreeKickShot) => 4,
                (0, _) => 2,
                (n, RestartKind::FreeKickShot) => usize::from(n),
                (n, _) => usize::from(n).min(3),
            };
            // The wall takes the near-post side: its end man stands on the
            // line from the ball to just outside the near post, and it
            // builds in towards the middle. From straight in front it takes
            // one side and the keeper the other.
            let mid = w / 2.0;
            let half = GOAL_WIDTH / 2.0;
            let near = if (spot.1 - mid).abs() < 1.0 {
                if self.rng.chance(0.5) {
                    1.0
                } else {
                    -1.0
                }
            } else {
                (spot.1 - mid).signum()
            };
            let post = (goal.0, mid + near * (half + 0.3));
            let dp = dist(spot, post).max(1.0);
            let u = ((post.0 - spot.0) / dp, (post.1 - spot.1) / dp);
            let c = (spot.0 + u.0 * TEN_YARDS(), spot.1 + u.1 * TEN_YARDS());
            // Across the line of the kick, towards the middle of the goal.
            let across = (-u.1, u.0);
            let inward = if across.0 * (goal.0 - c.0) + across.1 * (mid - c.1) >= 0.0 { across } else { (u.1, -u.0) };
            let mut wall: Vec<usize> =
                self.on_pitch(def).into_iter().filter(|&i| self.agents[i].slot.position != GK && !up.contains(&i) && spots[i].is_none()).collect();
            if wall.len() < n {
                wall = self.on_pitch(def).into_iter().filter(|&i| self.agents[i].slot.position != GK && !up.contains(&i)).collect();
            }
            wall.sort_by(|&a, &b| dist(self.pos(a), c).total_cmp(&dist(self.pos(b), c)));
            wall.truncate(n);
            for (j, &i) in wall.iter().enumerate() {
                let off = j as f32 * 0.75;
                spots[i] = Some((c.0 + inward.0 * off, c.1 + inward.1 * off));
            }
            // The keeper takes the far side, a little across from the
            // middle: near enough to get to the one that comes over the wall.
            if let Some(gk) = self.keeper(def) {
                let shift = if (spot.1 - mid).abs() < 2.0 { 0.8 } else { 1.15 };
                spots[gk] = Some((gx - dir * 1.4, mid - near * shift));
            }
            self.wall = wall;
            // The rest defend as in open play with the ball at the spot:
            // each picks up the man in his space, goal-side, and the back
            // line holds its depth for offside.
        } else {
            self.wall.clear();
            // Further out there is no wall. The nearest man stands ten
            // yards off the ball on its way to goal, to stop it being taken
            // quickly or played straight up the middle, and the rest defend
            // as in open play with the ball at the spot.
            if is_fk {
                let own = self.goal_centre(team);
                let d = dist(spot, own).max(1.0);
                let c = (spot.0 + (own.0 - spot.0) / d * (TEN_YARDS() + 0.3), spot.1 + (own.1 - spot.1) / d * (TEN_YARDS() + 0.3));
                let blocker = self
                    .on_pitch(def)
                    .into_iter()
                    .filter(|&i| self.agents[i].slot.position != GK && spots[i].is_none())
                    .min_by(|&a, &b| dist(self.pos(a), c).total_cmp(&dist(self.pos(b), c)).then(a.cmp(&b)));
                if let Some(b) = blocker {
                    spots[b] = Some(self.restart_clamp(b, c));
                }
                if let Some(gk) = self.keeper(def) {
                    spots[gk] = Some((self.to_x(def, 0.055), w / 2.0));
                }
            }
        }
        if r.kind != RestartKind::KickOff {
            spots[t] = Some(if r.kind == RestartKind::Penalty { (spot.0 - dir * 2.0, spot.1) } else { spot });
        } else {
            spots[t] = Some((spot.0 - dir * 0.4, spot.1));
        }
        self.spots = spots;
        self.restart = Some(r);
    }

    /// Keeps the other side the proper distance from a restart.
    fn restart_clamp(&self, i: usize, p: (f32, f32)) -> (f32, f32) {
        let Some(r) = &self.restart else { return p };
        if self.agents[i].team == r.team {
            return p;
        }
        let min = match r.kind {
            RestartKind::ThrowIn | RestartKind::ShortThrow | RestartKind::LongThrow => 2.5,
            RestartKind::GoalKick | RestartKind::Penalty => 0.0,
            _ => TEN_YARDS() + 0.3,
        };
        let mut p = p;
        let d = dist(p, r.spot);
        if d < min {
            let own = (self.own_goal_x(self.agents[i].team), self.width() / 2.0);
            let (ux, uy) = if d > 0.2 {
                ((p.0 - r.spot.0) / d, (p.1 - r.spot.1) / d)
            } else {
                let dd = dist(own, r.spot).max(0.1);
                ((own.0 - r.spot.0) / dd, (own.1 - r.spot.1) / dd)
            };
            p = (r.spot.0 + ux * min, r.spot.1 + uy * min);
        }
        if r.kind == RestartKind::GoalKick && self.in_box(r.team, p) {
            let dir = if r.team == 0 { 1.0 } else { -1.0 };
            p.0 = self.own_goal_x(r.team) + dir * 18.0;
        }
        (p.0.clamp(0.5, self.length() - 0.5), p.1.clamp(0.5, self.width() - 0.5))
    }

    /// One tick of waiting for a restart: the ball is put down, and the
    /// kick is taken when the taker is over it and the wait is up.
    fn dead_ball_step(&mut self) {
        let Some(mut r) = self.restart.clone() else {
            self.loose_ball(None, (0.0, 0.0, 0.0));
            return;
        };
        if !self.agents[r.taker].on_pitch || self.agents[r.taker].team != r.team {
            match self.nearest(r.team, r.spot, None) {
                Some(n) => {
                    r.taker = n;
                    self.restart = Some(r.clone());
                    self.place_for_restart();
                }
                None => {
                    self.restart = None;
                    return;
                }
            }
        }
        if self.net.is_some() && self.clock < r.ball_at {
            self.net_step();
        }
        if self.clock >= r.ball_at {
            self.net = None;
            self.bx = r.spot.0;
            self.by = r.spot.1;
            self.bz = 0.0;
        }
        let there = dist(self.pos(r.taker), r.spot) < 1.6;
        if self.clock >= r.ready_at && there {
            self.take_restart(r);
        } else if self.clock >= r.deadline {
            // The taker never got there: whoever is nearest takes it.
            if let Some(n) = self.nearest(r.team, r.spot, None) {
                if let Some(x) = self.restart.as_mut() {
                    x.taker = n;
                    x.deadline = self.clock + 6.0;
                }
                if let Some(s) = self.spots.get_mut(n) {
                    *s = Some(r.spot);
                }
            }
        }
    }

    fn take_restart(&mut self, r: Restart) {
        self.restart = None;
        self.spots = Vec::new();
        self.sp_marks = Vec::new();
        let (t, team) = (r.taker, r.team);
        self.bx = r.spot.0;
        self.by = r.spot.1;
        self.bz = 0.0;
        self.stop_ball();
        self.give_ball(t);
        self.guard = Some(t);
        self.dead_ball = true;
        self.decision_timer = 0.3;
        match r.kind {
            RestartKind::KickOff => {
                self.push_note(team, NoteKind::KickOff);
                let mate = r.option.filter(|&m| self.agents[m].on_pitch && m != t).or_else(|| self.nearest(team, r.spot, Some(t)));
                if let Some(m) = mate {
                    self.pass(t, m);
                }
            }
            RestartKind::ThrowIn => {
                self.throw = true;
                self.no_offside = true;
                if self.to_frac(team, r.spot.0) < 0.33 && self.sheets[team].set_pieces.defensive_throws == ThrowStyle::Long {
                    self.clear(t);
                }
            }
            RestartKind::ShortThrow => {
                self.throw = true;
                self.no_offside = true;
                if let Some(rt) = &r.routine {
                    self.record_set_piece(team, RoutineKind::ThrowIn, Some(rt.name.clone()));
                }
                if let Some(o) = r.option.filter(|&o| self.agents[o].on_pitch && o != t) {
                    self.pass(t, o);
                }
            }
            RestartKind::LongThrow => {
                self.throw = true;
                self.no_offside = true;
                let delivery = r.routine.as_ref().map(|x| x.delivery).unwrap_or(Delivery::Mixed);
                self.record_set_piece(team, RoutineKind::ThrowIn, r.routine.as_ref().map(|x| x.name.clone()));
                self.set_piece = Some(SetPiece { team, kind: RoutineKind::ThrowIn, right: r.right, delivery });
                let aim = self.delivery_point(team, delivery, r.spot.1);
                let accuracy = 0.3 + 0.55 * self.attr(t, |a| a.long_throws) - self.weather_pass_penalty(true);
                self.deliver(t, aim, accuracy, 15.0);
            }
            RestartKind::GoalKick => {
                self.goal_kick = true;
                self.no_offside = true;
            }
            RestartKind::Corner => {
                self.no_offside = true;
                self.record_set_piece(team, RoutineKind::Corner, r.routine.as_ref().map(|x| x.name.clone()));
                // Rare intentional Olympic goal attempt by elite corner specialists.
                let elite_corner = self.attr(t, |a| a.corners) >= 0.82 && self.attr_or(t, |a| a.technique, |a| a.corners) >= 0.80;
                if elite_corner && self.rng.chance(0.025) {
                    self.set_piece = Some(SetPiece { team, kind: RoutineKind::Corner, right: r.right, delivery: Delivery::FarPost });
                    self.pending_olympic = Some(t);
                    let gx = self.attack_goal_x(team);
                    let far_y = self.width() / 2.0 + if r.spot.1 < self.width() / 2.0 { 2.8 } else { -2.8 };
                    let accuracy = (self.cross_accuracy(t) + 0.08).min(0.96);
                    self.deliver(t, (gx, far_y), accuracy, (self.cross_speed(team) + 2.5).min(24.0));
                } else {
                    match &r.routine {
                        None => {
                            // No routine: an ordinary cross, but the defenders
                            // still mark the way they were told to.
                            self.set_piece = Some(SetPiece { team, kind: RoutineKind::Corner, right: r.right, delivery: Delivery::Mixed });
                            self.cross(t);
                        }
                        Some(rt) if rt.delivery == Delivery::Short && r.option.is_some_and(|o| self.agents[o].on_pitch && o != t) => {
                            self.pass(t, r.option.unwrap_or(t));
                        }
                        Some(rt) => {
                            self.set_piece = Some(SetPiece { team, kind: RoutineKind::Corner, right: r.right, delivery: rt.delivery });
                            let aim = self.delivery_point(team, rt.delivery, r.spot.1);
                            let accuracy = self.cross_accuracy(t);
                            self.deliver(t, aim, accuracy, self.cross_speed(team));
                        }
                    }
                }
            }
            RestartKind::FreeKick => {}
            RestartKind::FreeKickShort => {
                if let Some(rt) = &r.routine {
                    self.record_set_piece(team, RoutineKind::FreeKick, Some(rt.name.clone()));
                }
                if let Some(o) = r.option.filter(|&o| self.agents[o].on_pitch && o != t) {
                    if self.to_frac(team, r.spot.0) > 0.45 && self.attr(t, |a| a.decisions) >= 0.68 && self.rng.chance(0.22) {
                        let (tid, oid) = (self.agents[t].player.id, self.agents[o].player.id);
                        self.push_note(team, NoteKind::QuickFreeKick { taker: tid, target: oid });
                    }
                    self.pass(t, o);
                }
            }
            RestartKind::FreeKickCross => {
                let delivery = r.routine.as_ref().map(|x| x.delivery).unwrap_or(Delivery::Mixed);
                self.record_set_piece(team, RoutineKind::FreeKick, r.routine.as_ref().map(|x| x.name.clone()));
                self.set_piece = Some(SetPiece { team, kind: RoutineKind::FreeKick, right: r.right, delivery });
                let aim = self.delivery_point(team, delivery, r.spot.1);
                let accuracy = self.cross_accuracy(t) + 0.05 - 0.05 * (1.0 - self.sheets[team].drill.set_pieces);
                self.deliver(t, aim, accuracy, self.cross_speed(team));
            }
            RestartKind::FreeKickShot => {
                count(2);
                self.record_set_piece(team, RoutineKind::FreeKick, r.routine.as_ref().map(|x| x.name.clone()));
                // A bigger wall covers more of the goal.
                let wall = match self.sheets[1 - team].set_pieces.wall {
                    0 => 4.0,
                    n => f32::from(n),
                };
                let fk_skill = self.attr(t, |a| a.free_kick_taking);
                let flair = self.attr(t, |a| a.flair);
                if fk_skill >= 0.72 && flair >= 0.70 && self.rng.chance(0.14) {
                    // Under-the-wall daisy-cutter; well-drilled defences deploy a draft excluder.
                    let excluder_chance = (0.35 + 0.45 * self.sheets[1 - team].drill.set_pieces).clamp(0.25, 0.82);
                    let tid = self.agents[t].player.id;
                    if self.rng.chance(f64::from(excluder_chance)) {
                        self.push_note(team, NoteKind::UnderWallFreeKick { taker: tid, blocked_by_excluder: true });
                        let ang = self.rng.uniform(0.0, std::f64::consts::TAU) as f32;
                        self.loose_ball(Some(t), (6.0 * ang.cos(), 6.0 * ang.sin(), 0.4));
                        return;
                    }
                    self.push_note(team, NoteKind::UnderWallFreeKick { taker: tid, blocked_by_excluder: false });
                    let xg = (0.065 + 0.05 * fk_skill).min(0.14);
                    self.shot_free_kick = true;
                    self.take_shot(t, xg, false);
                    return;
                }
                let xg = (0.045 + 0.04 * fk_skill) * (1.0 + 0.06 * (4.0 - wall));
                self.shot_free_kick = true;
                self.take_shot(t, xg, false);
            }
            RestartKind::Penalty => {
                count(3);
                if let Some(k) = self.keeper(1 - team) {
                    let ecc = self.attr_or(k, |a| a.eccentricity, |a| a.aggression);
                    if ecc >= 0.65 && self.rng.chance(0.22) {
                        let (kid, tid) = (self.agents[k].player.id, self.agents[t].player.id);
                        self.push_note(1 - team, NoteKind::KeeperMindGames { keeper: kid, taker: tid });
                    }
                }
                self.take_shot(t, 0.76, true);
            }
        }
    }

    // ----- possession -------------------------------------------------------------

    /// `i` has the ball under control.
    pub(super) fn give_ball(&mut self, i: usize) {
        // Recoveries (including same-side loose balls) are new contacts.
        // Only a completed delivery below can give this carrier pass cues.
        self.clear_reception();
        self.receive(i);
        if self.ball != Ball::Held(i) {
            self.mark_move(i, MoveKind::Control, None);
        }
        if TRACE.load(std::sync::atomic::Ordering::Relaxed) {
            eprintln!(
                "  {:.1} GOT {} t{} {:?} at ({:.0},{:.0}) pressure {:.1}",
                self.clock,
                i,
                self.agents[i].team,
                self.agents[i].slot.position,
                self.agents[i].x,
                self.agents[i].y,
                self.pressure(i, 3.0)
            );
        }
        let team = self.agents[i].team;
        let was_loose = matches!(self.ball, Ball::Free) && !(!self.kick.settled && self.kick.kind == KickKind::Pass && self.kick.team != team);
        // A ball played to him by a team-mate gave him its time in the air
        // to look round before it arrived.
        let flight = if matches!(self.ball, Ball::Free) && !self.kick.settled && self.kick.team == team && matches!(self.kick.kind, KickKind::Pass | KickKind::Cross) {
            (self.clock - self.kick.at).max(0.0)
        } else {
            0.0
        };
        let prev_poss = self.possession_team;
        self.settle_kick(Some(i));
        if self.received_at == self.clock {
            self.received_weak = self.receiving_on_weaker_side(i);
            self.received_slow = self.kick.air == 0 && self.bvx.hypot(self.bvy) < PRESS_SLOW_BALL();
        }
        self.settle_shot(ShotEnd::Off);
        if prev_poss != team {
            count(9);
            if self.taint.is_some_and(|t| t.team != team && !t.held) {
                self.taint = None;
            }
            self.an.teams[team].possessions += 1;
            // Won back within five seconds of losing a settled spell on the
            // ball, or taken off a settled opponent in their half. Brief
            // touches in a scramble do not count.
            let theirs = self.clock - self.won_at[1 - team];
            let ours = self.won_at[1 - team] - self.won_at[team];
            if self.clock > 1.0 && theirs < 5.0 && ours >= 3.0 {
                self.an.teams[team].counter_press_wins += 1;
            }
            // A high turnover, as Opta counts it: within 40 m of their goal.
            if self.clock > 1.0 && theirs >= 3.0 && (1.0 - self.to_frac(team, self.agents[i].x)) * self.length() < 40.0 {
                self.an.teams[team].high_turnovers += 1;
            }
            self.won_at[team] = self.clock;
            self.won_x[team] = self.to_frac(team, self.agents[i].x);
            if was_loose {
                let id = self.agents[i].player.id;
                self.an.player(id, team as u8).poss_won += 1;
            }
        }
        self.record_touch(i);
        self.ball = Ball::Held(i);
        self.held_at = self.clock;
        self.touch_loose = 0.0;
        self.no_shot_until = self.clock + if self.pressure(i, 2.2) > 0.25 { TURN_TIME() } else { 0.0 };
        self.stop_ball();
        self.bz = 0.0;
        self.goal_kick = false;
        self.dead_ball = false;
        self.throw = false;
        self.headed_kick = false;
        self.restart_taker = None;
        self.no_offside = false;
        self.guard = None;
        self.claim = None;
        self.chasers.clear();
        self.last_touch = i;
        self.set_possession(team);
        self.dribble_target = None;
        self.agents[i].busy = 0.0;
        self.agents[i].dive = None;
        self.plan_now = true;
        let tempo = f32::from(self.instr(team).tempo) / 100.0;
        // The look he needs before his first choice: the situation decides
        // it, his reading of the game speeds it up, and the side's tempo
        // sets how much time it is in the habit of taking.
        let look = self.look_time(i, flight) * (0.6 + 0.8 * (1.0 - tempo)) * (0.75 + 0.5 * self.rng.f64() as f32);
        self.decision_timer = look.max(LOOK_MIN());
        let (wasting, on_win) = (self.instr(team).time_wasting, self.instr(team).on_win);
        if wasting && self.goals[team] > self.goals[1 - team] {
            self.decision_timer *= 1.0 + 0.5 * self.waste(team);
        }
        if self.since_won(team) < 0.01 {
            match on_win {
                OnWin::Counter => self.decision_timer *= 0.6 + 0.3 * (1.0 - self.sheets[team].drill.transition),
                OnWin::HoldShape => self.decision_timer *= 1.3,
                OnWin::Balanced => {}
            }
        }
        if self.has(i, PlayerTrait::DwellsOnBall) {
            self.decision_timer *= 1.35;
        }
        // Told to waste time: he dwells on it when his side is ahead.
        if self.beh(i).time_waste && self.goals[team] > self.goals[1 - team] {
            self.decision_timer *= 1.3;
        }
        let gk = self.agents[i].slot.position == GK;
        if gk && self.instr(team).distribution == crate::tactics::Distribution::QuickThrow {
            // Up and out at once, before the opponent is back in shape.
            self.decision_timer = QUICK_THROW_HOLD();
        } else if gk {
            self.decision_timer = self.decision_timer.max(1.2);
            if self.has(i, PlayerTrait::DistributesQuickly) {
                self.decision_timer *= 0.5;
            }
        } else if dist(self.pos(i), self.goal_centre(team)) < 20.0 && self.shot_xg(i) > 0.1 {
            // A chance: no time to dwell on it.
            self.decision_timer = self.decision_timer.min(0.3);
        }
        self.settle_to = self.settle_spot(i, self.decision_timer);
    }

    /// Whether an opponent who has just played a pass cut it out on its way
    /// to its man: below head height, after it left the boot, before it ran
    /// past the spot it was aimed at and while it still had pace on it.
    fn pass_cut_out(&self, k: &Kick) -> bool {
        if self.bz > HEAD_LOW() || self.clock - k.at < 0.3 {
            return false;
        }
        let (dx, dy) = (k.target.0 - k.from.0, k.target.1 - k.from.1);
        let len2 = (dx * dx + dy * dy).max(1.0);
        let along = ((self.bx - k.from.0) * dx + (self.by - k.from.1) * dy) / len2;
        let past = along * len2.sqrt() > len2.sqrt() + 1.5;
        !past && self.bvx.hypot(self.bvy) >= 2.5
    }

    /// Books the result of the last kick once somebody plays the ball
    /// (`by`), or it goes dead (`None`).
    pub(super) fn settle_kick(&mut self, by: Option<usize>) {
        let k = self.kick;
        if k.settled {
            return;
        }
        self.kick.settled = true;
        let passed = matches!(k.kind, KickKind::Pass | KickKind::Cross);
        if k.kind == KickKind::Pass {
            let d = dist(k.from, k.target);
            let class = if d < 15.0 {
                0
            } else if d < 30.0 {
                1
            } else {
                2
            };
            let end = match by {
                Some(r) if self.agents[r].team == k.team => 0,
                Some(_) => 1,
                None => 2,
            };
            count(24 + class * 3 + end);
            if TRACE.load(std::sync::atomic::Ordering::Relaxed) {
                eprintln!("   PASS air={} class={} end={}", k.air, class, end);
            }
            if TRACE.load(std::sync::atomic::Ordering::Relaxed) && end == 1 && class < 2 {
                let o = by.unwrap();
                let m = k.to.map(|m| self.pos(m));
                eprintln!(
                    "   LOST pass {:.0}m from ({:.0},{:.0}) to ({:.0},{:.0}) after {:.1}s at ({:.0},{:.0}) z{:.1} v{:.1}; by {} {:?} chaser={} recv at {:?} air={} kb={}",
                    d, k.from.0, k.from.1, k.target.0, k.target.1, self.clock - k.at, self.bx, self.by, self.bz, self.body().speed3(), o,
                    self.agents[o].slot.position, self.chasers.contains(&o), m, k.air, self.agents[k.kicker].busy
                );
            }
        }
        let minute = self.minute_now();
        match by {
            Some(r) if self.agents[r].team == k.team && r != k.kicker && passed => {
                self.received_at = self.clock;
                let here = self.pos(r);
                self.received_back = self.to_frac(k.team, here.0) < self.to_frac(k.team, k.from.0) - 0.03;
                let progress = (self.to_frac(k.team, here.0) - self.to_frac(k.team, k.from.0)).abs();
                self.received_sideways = progress < 0.04 && (here.1 - k.from.1).abs() > 10.0;
                self.received_by_full_back = matches!(self.agents[r].slot.position, LB | RB);
                let (from_id, to_id) = (self.agents[k.kicker].player.id, self.agents[r].player.id);
                let (x0, y0) = self.frame(k.team, k.from);
                let (x1, y1) = self.frame(k.team, here);
                let gained = x1 - x0;
                let progressive = gained >= 0.1 && x1 >= 0.4;
                {
                    let pa = self.an.player(from_id, k.team as u8);
                    pa.passes_completed += 1;
                    if progressive {
                        pa.progressive += 1;
                    }
                }
                self.an.pass(k.team, from_id, to_id);
                self.an.passes.push(PassRecord {
                    team: k.team as u8,
                    player: from_id,
                    receiver: Some(to_id),
                    minute,
                    x0,
                    y0,
                    x1,
                    y1,
                    completed: true,
                    progressive,
                    key_pass: false,
                    assist: false,
                    shot_xg: 0.0,
                });
                self.stats[k.team].passes_completed += 1;
                if let Some(dm) = self
                    .an
                    .decisions
                    .iter_mut()
                    .rev()
                    .take(6)
                    .find(|d| {
                        d.actor_id == from_id
                            && matches!(d.action, super::analysis::DecisionAction::Pass | super::analysis::DecisionAction::Cross)
                            && d.minute.abs_diff(minute) <= 1
                    })
                {
                    dm.succeeded = true;
                }
                self.agents[k.kicker].stats.rating += 0.012;
                self.last_passer = Some(k.kicker);
                self.last_pass_idx = Some(self.an.passes.len() - 1);
            }
            Some(o) if self.agents[o].team != k.team => {
                if passed {
                    let from_id = self.agents[k.kicker].player.id;
                    let (x0, y0) = self.frame(k.team, k.from);
                    let (x1, y1) = self.frame(k.team, self.pos(o));
                    self.an.passes.push(PassRecord {
                        team: k.team as u8,
                        player: from_id,
                        receiver: None,
                        minute,
                        x0,
                        y0,
                        x1,
                        y1,
                        completed: false,
                        progressive: false,
                        key_pass: false,
                        assist: false,
                        shot_xg: 0.0,
                    });
                }
                if k.kind == KickKind::Pass {
                    // An interception is a pass cut out on its way to its
                    // man. A long ball headed away, a ball picked up after it
                    // ran past its man or died, and one charged down as it
                    // left the boot are won all the same, but not that way.
                    let cut_out = self.pass_cut_out(&k);
                    let kind = if cut_out { ActionKind::Interception } else { ActionKind::Recovery };
                    self.record_action(o, kind);
                    self.agents[k.kicker].stats.rating -= 0.04;
                    self.agents[o].stats.rating += if cut_out { 0.05 } else { 0.03 };
                }
                self.last_passer = None;
                self.last_pass_idx = None;
            }
            Some(_) => {
                if !passed {
                    self.last_passer = None;
                    self.last_pass_idx = None;
                }
            }
            None => {
                if passed {
                    let from_id = self.agents[k.kicker].player.id;
                    let (x0, y0) = self.frame(k.team, k.from);
                    let (x1, y1) = self.frame(k.team, self.ball_pos());
                    self.an.passes.push(PassRecord {
                        team: k.team as u8,
                        player: from_id,
                        receiver: None,
                        minute,
                        x0,
                        y0,
                        x1,
                        y1,
                        completed: false,
                        progressive: false,
                        key_pass: false,
                        assist: false,
                        shot_xg: 0.0,
                    });
                }
                if k.kind == KickKind::Pass {
                    self.agents[k.kicker].stats.rating -= 0.03;
                }
                self.last_passer = None;
                self.last_pass_idx = None;
            }
        }
    }

    /// Books a shot once it is known how it ended.
    fn settle_shot(&mut self, end: ShotEnd) {
        let Some(s) = self.shot.take() else { return };
        // A shot an outfield player got something on is a blocked shot,
        // whoever plays the ball next, unless it still goes in.
        let end = if s.blocked && !matches!(end, ShotEnd::Goal) { ShotEnd::Blocked } else { end };
        let goal = matches!(end, ShotEnd::Goal);
        let on_target = goal || matches!(end, ShotEnd::Saved(_));
        let player = self.agents[s.shooter].player.id;
        if on_target {
            self.an.player(player, s.team as u8).shots_on_target += 1;
        }
        let shot_min = s.minute + s.stoppage;
        if let Some(dm) = self
            .an
            .decisions
            .iter_mut()
            .rev()
            .take(6)
            .find(|d| d.actor_id == player && d.action == super::analysis::DecisionAction::Shot && d.minute.abs_diff(shot_min) <= 1)
        {
            dm.succeeded = on_target;
            dm.outcome_goal = goal;
        }
        if goal {
            if let Some(idx) = s.key_pass_idx {
                if let Some(pr) = self.an.passes.get_mut(idx) {
                    pr.assist = true;
                }
            }
        }
        if let Some(k) = s.set_piece {
            if let Some(r) = self.an.set_pieces.get_mut(k) {
                r.shot = true;
                r.goal |= goal;
                r.xg += s.xg;
            }
        }
        let since_won = self.clock - self.won_at[s.team];
        let phase = if s.penalty {
            Phase::Penalty
        } else if s.set_piece.is_some() {
            Phase::SetPiece
        } else if self.clock - self.crossed_at[s.team] < 6.0 {
            Phase::Cross
        } else if since_won < 12.0 && self.won_x[s.team] > 0.5 {
            Phase::Pressing
        } else if since_won < 15.0 && self.won_x[s.team] <= 0.5 {
            Phase::Counter
        } else {
            Phase::OpenPlay
        };
        self.an.shots.push(ShotRecord {
            team: s.team as u8,
            player,
            minute: s.minute + s.stoppage,
            x: s.at.0,
            y: s.at.1,
            xg: s.xg,
            on_target,
            goal,
            header: s.header,
            set_piece: s.set_piece.is_some(),
            phase,
        });
        self.events.push(MatchEvent {
            minute: s.minute,
            stoppage: s.stoppage,
            team: s.team as u8,
            frame: s.frame,
            kind: EventKind::Shot { player, on_target, xg: s.xg },
        });
        if on_target {
            self.stats[s.team].on_target += 1;
        }
        if s.penalty && !goal {
            let keeper = match end {
                ShotEnd::Saved(k) => Some(k),
                _ => None,
            };
            self.pds_penalty_missed(s.shooter, keeper);
        }
        match end {
            ShotEnd::Goal => count(14),
            ShotEnd::Saved(k) => {
                count(13);
                self.pds_save(k, s.xg);
                self.agents[s.shooter].stats.rating += 0.12;
                self.agents[k].stats.rating += 0.25;
                let id = self.agents[k].player.id;
                let team = self.agents[k].team as u8;
                self.push_event(team, EventKind::Save { keeper: id });
            }
            ShotEnd::Blocked => count(7),
            ShotEnd::Off => self.agents[s.shooter].stats.rating -= 0.05,
        }
    }

    // ----- the ball in flight -----------------------------------------------------

    /// Moves a free ball on by one tick, in small steps so that nothing it
    /// passes is missed.
    fn fly(&mut self) {
        let mu = self.friction();
        let v = self.body().speed3();
        let n = flight_steps(v, self.shot.is_some());
        #[cfg(test)]
        let n = if self.legacy_flight { ((v * DT / 0.4).ceil() as usize).clamp(1, 9) } else { n };
        let h = DT / n as f32;
        for step in 1..=n {
            let prev = self.body();
            let mut b = prev;
            b.step(h, mu);
            self.set_body(b);
            self.flight_ms = Some(((n - step) * 100 / n) as u8);
            if prev.airborne() && prev.vz < -1.6 && b.z == 0. {
                self.impact(MoveKind::Bounce, Surface::Grass, prev.speed3(), b.spin);
            }
            if self.crossed_line(prev) || self.contacts(prev, h) {
                break;
            }
            if self.record && n % 3 == 0 && step < n && step % (n / 3) == 0 {
                self.flight_samples[step / (n / 3) - 1] = Some(self.contact_position());
            }
        }
    }

    /// Goals, the woodwork and the ball going out. True when the ball's
    /// flight ended or changed.
    fn crossed_line(&mut self, prev: BallBody) -> bool {
        let (l, w) = (self.length(), self.width());
        let b = self.body();
        if b.x < 0.0 || b.x > l {
            let gx = if b.x < 0.0 { 0.0 } else { l };
            let t = if (b.x - prev.x).abs() > 1e-6 { ((gx - prev.x) / (b.x - prev.x)).clamp(0.0, 1.0) } else { 1.0 };
            let y = prev.y + (b.y - prev.y) * t;
            let z = prev.z + (b.z - prev.z) * t;
            let off = (y - w / 2.0).abs();
            let half = GOAL_WIDTH / 2.0;
            let post = (off - half).abs() < 0.11 && z < GOAL_HEIGHT + 0.1;
            let bar = off < half && (z - GOAL_HEIGHT).abs() < 0.1;
            if post || bar {
                if let Some(s) = self.shot {
                    let id = self.agents[s.shooter].player.id;
                    self.push_note(s.team, NoteKind::Woodwork { player: id, bar: bar && !post });
                }
                self.settle_shot(ShotEnd::Off);
                self.settle_kick(None);
                self.hit_frame(b, gx, y, z, post);
                let last = self.last_touch;
                self.kick = Kick { kind: KickKind::Touch, settled: true, offside: 0, tight: 0, held: 0, to: None, at: self.clock, ..self.kick };
                self.last_touch = last;
                self.refresh_path();
                self.wake(0.25);
                return true;
            }
            if off < half && z < GOAL_HEIGHT {
                if self.kick.from_throw {
                    // Law 15: a goal cannot be scored directly from a throw-in
                    // (goal kick if into the opponent's goal, corner if into own goal).
                    self.bx = if gx == 0.0 { -1.0 } else { l + 1.0 };
                    self.by = y;
                    self.bz = 0.0;
                    let throw_team = self.kick.team;
                    self.out_of_play(throw_team, (b.x, y));
                    return true;
                }
                let goals = self.goals;
                self.bx = gx;
                self.by = y;
                self.bz = z;
                self.goal_scored(if gx == 0. { 1 } else { 0 });
                if self.goals != goals {
                    self.start_net(BallBody { x: gx, y, z, ..b });
                }
                return true;
            }
            self.bx = if gx == 0.0 { -1.0 } else { l + 1.0 };
            self.by = y;
            self.bz = 0.0;
            let last_team = self.agents[self.last_touch].team;
            self.out_of_play(last_team, (b.x, y));
            return true;
        }
        if b.y < 0.0 || b.y > w {
            self.by = if b.y < 0.0 { -0.8 } else { w + 0.8 };
            self.bz = 0.0;
            let last_team = self.agents[self.last_touch].team;
            self.out_of_play(last_team, (b.x, b.y));
            return true;
        }
        false
    }

    fn goal_scored(&mut self, team: usize) {
        let shot = self.shot;
        if TRACE.load(std::sync::atomic::Ordering::Relaxed) {
            if let (Some(_), Some(k)) = (shot, self.keeper(1 - team)) {
                let a = &self.agents[k];
                eprintln!(
                    "  GOAL() from ({:.0},{:.0}) d={:.1} flight {:.2}s crossing y={:.1}; keeper at ({:.1},{:.1}) miss {:.1} dive {:?} dive_at {:.2} busy {:.1} v={:.0}",
                    self.kick.from.0,
                    self.kick.from.1,
                    dist(self.kick.from, self.goal_centre(team)),
                    self.clock - self.kick.at,
                    self.by,
                    a.x,
                    a.y,
                    (a.y - self.by).abs(),
                    a.dive,
                    a.dive_at - self.kick.at,
                    a.busy,
                    self.body().speed()
                );
            }
        }
        let last = self.last_touch;
        let (scorer, own_goal, penalty) = match shot {
            Some(s) if s.team == team => (s.shooter, false, s.penalty),
            _ if self.agents[last].team == team => (last, false, false),
            _ => (last, true, false),
        };
        // VAR checks every goal: an offside nobody flagged in the build-up,
        // or (now and then) a foul or a handball the referee missed. Without
        // VAR the goal stands and only the replays tell.
        let var = self.cond.referee.var;
        let taint = self.taint.take().filter(|t| t.team == team && !own_goal);
        let ruled_out = match taint {
            Some(t) if var > 0 => {
                let name = self.agents[t.player].player.name.clone();
                let cm = (t.margin * 100.0).round().max(1.0);
                Some((format!("Offside in the build-up: {name} was {cm} cm off"), Some(t.spot)))
            }
            Some(t) => {
                let name = self.agents[t.player].player.name.clone();
                let text = format!("Replays show {name} was offside in the build-up, but the goal stands.");
                self.push_note(1 - team, NoteKind::Tactical { text });
                None
            }
            None if var > 0 && !own_goal && !penalty && self.rng.chance(f64::from(VAR_FOUL_RATE())) => {
                let reason = if self.rng.chance(0.6) { "Foul in the build-up" } else { "Handball in the build-up" };
                Some((reason.to_string(), None))
            }
            None => None,
        };
        if let Some((reason, at)) = ruled_out {
            self.settle_shot(ShotEnd::Off);
            let id = self.agents[scorer].player.id;
            self.push_note(team, NoteKind::VarDisallowed { scorer: id, reason });
            self.last_passer = None;
            self.kick.settled = true;
            self.stoppage += 60.0;
            let def = 1 - team;
            let spot = at.unwrap_or((if def == 0 { 9.0 } else { self.length() - 9.0 }, self.width() / 2.0));
            self.begin_restart(RestartKind::FreeKick, def, spot, None, 40.0);
            self.place_for_restart();
            return;
        }
        let panenka_taker = self.pending_panenka.take();
        let olympic_taker = self.pending_olympic.take();
        if shot.is_some_and(|s| s.team == team) {
            self.settle_shot(ShotEnd::Goal);
            if let Some(pt) = panenka_taker.filter(|&p| p == scorer) {
                let tid = self.agents[pt].player.id;
                self.push_note(team, NoteKind::Panenka { taker: tid, scored: true });
            }
        } else {
            self.settle_shot(ShotEnd::Off);
            if !own_goal {
                if olympic_taker.is_some_and(|ot| ot == scorer) || self.set_piece.is_some_and(|sp| sp.kind == RoutineKind::Corner) {
                    let tid = self.agents[scorer].player.id;
                    self.push_note(team, NoteKind::OlympicGoal { taker: tid });
                }
                // Direct goal from a whipped cross, corner, or deflection off an attacker:
                // credit it as a shot on target & goal in analytics (Opta/FIFA standard).
                let id = self.agents[scorer].player.id;
                let (minute, stoppage) = self.minute();
                let frame = if self.record { self.step / FRAME_EVERY } else { 0 };
                let at = self.frame(team, self.kick.from);
                let xg_stat = 0.04;
                self.stats[team].shots += 1;
                self.stats[team].on_target += 1;
                self.stats[team].xg += xg_stat;
                {
                    let pa = self.an.player(id, team as u8);
                    pa.shots += 1;
                    pa.shots_on_target += 1;
                    pa.xg += xg_stat;
                }
                self.an.shots.push(ShotRecord {
                    team: team as u8,
                    player: id,
                    minute: minute + stoppage,
                    x: at.0,
                    y: at.1,
                    xg: xg_stat,
                    on_target: true,
                    goal: true,
                    header: false,
                    set_piece: self.set_piece.is_some(),
                    phase: if self.set_piece.is_some() { Phase::SetPiece } else { Phase::Cross },
                });
                self.events.push(MatchEvent {
                    minute,
                    stoppage,
                    team: team as u8,
                    frame,
                    kind: EventKind::Shot { player: id, on_target: true, xg: xg_stat },
                });
            }
        }
        self.goals[team] += 1;
        self.last_big = self.clock;
        self.stoppage += 30.0;
        let id = self.agents[scorer].player.id;
        if own_goal {
            count(22);
            self.agents[scorer].stats.rating -= 0.6;
            self.push_event(team as u8, EventKind::Goal { scorer: id, assist: None, penalty: false, own_goal: true });
            self.pds_goal(team, scorer, true);
        } else {
            self.agents[scorer].stats.goals += 1;
            self.agents[scorer].stats.rating += 1.0;
            let assist = self.last_passer.filter(|&a| a != scorer && self.agents[a].team == team && !penalty);
            let assist_id = assist.map(|a| {
                self.agents[a].stats.assists += 1;
                self.agents[a].stats.rating += 0.6;
                self.agents[a].player.id
            });
            if let Some(k) = self.keeper(1 - team) {
                self.agents[k].stats.rating -= 0.25;
            }
            self.push_event(team as u8, EventKind::Goal { scorer: id, assist: assist_id, penalty, own_goal: false });
            self.pds_goal(team, scorer, false);
        }
        self.last_passer = None;
        self.kick.settled = true;
        let centre = (self.length() / 2.0, self.width() / 2.0);
        let wait = 50.0 + self.rng.uniform(0.0, 15.0) as f32;
        let taker = self.on_pitch(1 - team).into_iter().max_by(|&a, &b| self.agents[a].slot.x.total_cmp(&self.agents[b].slot.x));
        self.begin_restart(RestartKind::KickOff, 1 - team, centre, taker, wait);
        if let Some(r) = self.restart.as_mut() {
            r.ball_at = self.clock + wait * 0.6;
        }
        self.celebration = if own_goal { None } else { Some(self.celebration_for(team, scorer)) };
        self.place_for_restart();
    }

    /// How `scorer` celebrates: a run towards the nearest corner flag at the
    /// end he attacks, for longer when the goal levels the game or puts his
    /// side ahead, and longer still late on; briefly when his side was
    /// already well ahead.
    fn celebration_for(&self, team: usize, scorer: usize) -> Celebration {
        let (l, w) = (self.length(), self.width());
        let from = self.pos(scorer);
        let corner = (self.attack_goal_x(team), if from.1 < w / 2.0 { 0.0 } else { w });
        let d = dist(from, corner).max(0.1);
        let run = CELEBRATE_RUN().min((d - 3.0).max(0.0));
        let spot = (
            (from.0 + (corner.0 - from.0) / d * run).clamp(1.5, l - 1.5),
            (from.1 + (corner.1 - from.1) / d * run).clamp(1.5, w - 1.5),
        );
        // The goal is already counted.
        let lead = i16::from(self.goals[team]) - i16::from(self.goals[1 - team]);
        let mut secs = CELEBRATE_SECONDS();
        if lead == 0 || lead == 1 {
            secs += 2.0;
        }
        if self.minute().0 >= 80 {
            secs += 1.0;
        }
        if lead >= 3 {
            secs = CELEBRATE_SECONDS() * 0.6;
        }
        Celebration { team, scorer, spot, until: self.clock + secs }
    }

    /// Where a player of the scoring side goes while a goal is celebrated:
    /// the scorer to his spot, team-mates near him to join him. `None` for
    /// everyone else (the keeper, players far away, the side that conceded),
    /// who head back for the kick-off as usual.
    fn celebrating(&self, c: Celebration, i: usize) -> Option<(usize, (f32, f32), f32)> {
        let a = &self.agents[i];
        if a.team != c.team || a.slot.position == GK || !self.agents[c.scorer].on_pitch {
            return None;
        }
        let max = self.max_speed(i);
        if i == c.scorer {
            return Some((i, c.spot, max * 0.9));
        }
        let him = self.pos(c.scorer);
        let d = dist(self.pos(i), him);
        if d > CELEBRATE_JOIN() {
            return None;
        }
        // Gather round him rather than on top of him.
        let ang = (i % 11) as f32 * 0.57;
        let to = (him.0 + ang.cos() * 1.3, him.1 + ang.sin() * 1.3);
        Some((i, to, (d * 1.2).clamp(WALK_SPEED(), max * 0.85)))
    }

    fn out_of_play(&mut self, last_team: usize, at: (f32, f32)) {
        let other = 1 - last_team;
        let (l, w) = (self.length(), self.width());
        if at.0 <= 0.0 || at.0 >= l {
            // Over a goal line: goal kick or corner.
            let defending = if at.0 <= 0.0 { 0 } else { 1 };
            if last_team == defending {
                self.corner(other, at);
            } else {
                let x = if defending == 0 { 5.5 } else { l - 5.5 };
                let y = w / 2.0 + if at.1 < w / 2.0 { -5.0 } else { 5.0 };
                let delay = match self.instr(defending).gk_speed {
                    GkSpeed::Quickly => 16.0,
                    GkSpeed::SlowDown => 38.0,
                    _ => 27.0,
                };
                count(16);
                let keeper = self.keeper(defending);
                self.begin_restart(RestartKind::GoalKick, defending, (x, y), keeper, delay);
                if let Some(r) = self.restart.as_ref() {
                    let taker_id = self.agents[r.taker].player.id;
                    self.push_note(defending, NoteKind::GoalKick { taker: taker_id });
                }
                self.place_for_restart();
            }
        } else {
            count(15);
            let y = if at.1 <= 0.0 { 0.3 } else { w - 0.3 };
            self.throw_in(other, (at.0.clamp(1.0, l - 1.0), y));
        }
    }

    /// A throw-in: a long throw into the box when a routine asks for one, the
    /// side's thrower when close by, else the nearest player.
    fn throw_in(&mut self, team: usize, spot: (f32, f32)) {
        let right = self.y_frac(team, spot.1) > 0.5;
        let frac = self.to_frac(team, spot.0);
        let routine = if frac > 0.55 { self.sheets[team].set_pieces.routine(RoutineKind::ThrowIn, right).cloned() } else { None };
        let routine = routine.filter(|r| r.throw != ThrowStyle::Long || frac > 0.72);
        let chosen = self.sheets[team].takers.throw_taker(right);
        let usual = |e: &Self, reach: f32| e.designated(team, chosen).filter(|&t| dist(e.pos(t), spot) < reach);
        let (kind, taker, delay) = match routine.as_ref().map(|r| r.throw) {
            Some(ThrowStyle::Short) => (RestartKind::ShortThrow, usual(self, 25.0), 10.0),
            Some(ThrowStyle::Long) => {
                let long = self.sheets[team].takers.long_throws;
                let thrower = self.designated(team, long).or_else(|| {
                    self.on_pitch(team)
                        .into_iter()
                        .filter(|&i| self.agents[i].slot.position != GK && self.attr(i, |a| a.long_throws) >= 0.6)
                        .max_by(|&a, &b| self.attr(a, |x| x.long_throws).total_cmp(&self.attr(b, |x| x.long_throws)))
                });
                match thrower {
                    Some(t) => (RestartKind::LongThrow, Some(t), 20.0),
                    None => (RestartKind::ThrowIn, usual(self, 20.0), 15.0),
                }
            }
            _ => (RestartKind::ThrowIn, usual(self, 20.0), 15.0),
        };
        let is_long = kind == RestartKind::LongThrow;
        self.begin_restart(kind, team, spot, taker, delay);
        if let Some(r) = self.restart.as_ref() {
            let taker_id = self.agents[r.taker].player.id;
            self.push_note(team, NoteKind::ThrowIn { taker: taker_id, long: is_long });
        }
        self.place_for_restart();
    }

    fn corner(&mut self, team: usize, at: (f32, f32)) {
        self.stats[team].corners += 1;
        count(5);
        let gx = self.attack_goal_x(team);
        let cx = if gx > 0.0 { self.length() - 0.5 } else { 0.5 };
        let cy = if at.1 < self.width() / 2.0 { 0.5 } else { self.width() - 0.5 };
        let right = self.y_frac(team, cy) > 0.5;
        // The chosen taker, else the best crosser.
        let chosen = self.sheets[team].takers.corner_taker(right);
        let taker = self.designated(team, chosen).or_else(|| {
            self.on_pitch(team)
                .into_iter()
                .filter(|&i| self.agents[i].slot.position != GK)
                .max_by(|&a, &b| self.attr(a, |x| x.corners).total_cmp(&self.attr(b, |x| x.corners)))
        });
        let Some(t) = taker else {
            self.begin_restart(RestartKind::FreeKick, team, (cx, cy), None, 10.0);
            return;
        };
        let id = self.agents[t].player.id;
        self.push_note(team, NoteKind::Corner { taker: id });
        self.begin_restart(RestartKind::Corner, team, (cx, cy), Some(t), 30.0);
        self.place_for_restart();
    }

    // ----- touches ------------------------------------------------------------------

    /// Players the ball has reached. True when one of them played it.
    fn contacts(&mut self, prev: BallBody, interval: f32) -> bool {
        for team in 0..2 {
            if let Some(k) = self.keeper(team) {
                if self.keeper_contact(k) || self.ball != Ball::Free {
                    return true;
                }
            }
        }
        let z = self.bz;
        if z > 2.8 {
            return false;
        }
        let bp = self.ball_pos();
        let k = self.kick;
        let since = self.clock - k.at;
        let shot = k.kind == KickKind::Shot && self.shot.is_some();
        // A shot, or a cross still on its way up from the boot: a defender
        // in its way throws a leg or his body at it.
        let blockable = shot || (k.kind == KickKind::Cross && !k.settled && since < 0.6);
        let dive_band = z > DIVE_LOW() && z <= HEAD_LOW() && !shot;
        let mut near: Vec<(usize, f32)> = Vec::new();
        for i in 0..self.agents.len().min(22) {
            let a = &self.agents[i];
            if !a.on_pitch || a.busy > 0.0 {
                continue;
            }
            if self.restart_taker == Some(i) || (i == k.kicker && since < if k.kind == KickKind::Touch { 0.3 } else { 0.9 }) {
                continue;
            }
            // A keeper in his area deals with a shot with his hands (see
            // `keeper_contact`); one it is out of reach of cannot block it.
            if shot && a.team != k.team && self.keeper_in_box(i) {
                continue;
            }
            // Test the path relative to the moving player, including a pass
            // that crosses the edge of their reach between two endpoints.
            let elapsed = DT - f32::from(self.flight_ms.unwrap_or(0)) * 0.001;
            let end = (bp.0 - a.x - a.vx * elapsed, bp.1 - a.y - a.vy * elapsed);
            if end.0.abs() > 5.0 || end.1.abs() > 5.0 {
                continue;
            }
            let start = (prev.x - a.x - a.vx * (elapsed - interval), prev.y - a.y - a.vy * (elapsed - interval));
            let d = swept_distance(start, end);
            #[cfg(test)]
            let d = if self.legacy_flight { dist((a.x, a.y), bp) } else { d };
            if d < 1.4 || (blockable && a.team != k.team && d < 1.4 + BLOCK_SLIDE()) || (dive_band && d < CONTROL_REACH() + DIVE_REACH()) {
                near.push((i, d));
            }
        }
        if near.is_empty() {
            return false;
        }
        // A direct free kick has to get over the wall, and the wall jumps.
        if k.kind == KickKind::Shot && self.shot.is_some() && !self.wall.is_empty() && since < 1.2 && dist(bp, k.from) < 13.0 {
            let wall = self.wall.clone();
            for &(i, d) in &near {
                if !wall.contains(&i) || self.agents[i].team == k.team || d > 0.8 {
                    continue;
                }
                let reach = 1.8 + 0.45 * self.phys_attr(i, |a| a.jumping) + (f32::from(self.agents[i].player.height_cm) - 180.0) * 0.01;
                if z < reach {
                    let p = if z < reach - 0.3 { 0.9 } else { 0.55 };
                    if self.rng.chance(p) {
                        count(23);
                        self.spend_action_energy(i, 0.6);
                        self.deflect(i);
                        return true;
                    }
                }
            }
        }
        if z > HEAD_LOW() {
            return self.aerial_contact(&near);
        }
        let mut cands: Vec<(usize, f32)> = Vec::new();
        for &(i, d) in &near {
            let reach = if blockable && self.agents[i].team != k.team && since >= 0.05 {
                // Anyone near a shot's path throws himself at it. One who
                // read it as it was shaped, and has had a moment to move,
                // stretches or slides further.
                let ready = ((since + 0.05) / 0.35).clamp(0.0, 1.0);
                BLOCK_REACH() + BLOCK_SLIDE() * self.anticipation(i) * ready
            } else if since < 0.3 && self.agents[i].team != k.team && k.kind != KickKind::Touch {
                // Too close to the kick to do anything but be hit by it, and
                // only a man the ball is played into can be hit.
                let (ox, oy) = (self.agents[i].x - k.from.0, self.agents[i].y - k.from.1);
                let v = (self.bvx * self.bvx + self.bvy * self.bvy).sqrt().max(0.1);
                if (ox * self.bvx + oy * self.bvy) / v < 0.8 {
                    continue;
                }
                0.3
            } else if k.to == Some(i) || self.clock >= self.agents[i].react_at {
                // The man it is played to, and anyone going for it, stretch
                // a leg as far as they can; one who has seen it but is not
                // going for it only puts a foot out. Whether the foot gets
                // there before the ball is past is another matter
                // (`foot_in_time`): the man it is for has watched it from
                // the boot and is set for it; a man cutting it out has to
                // read it and get across.
                let going = k.to == Some(i) || self.chasers.contains(&i);
                let own = (self.own_goal_x(self.agents[i].team), self.width() / 2.0);
                // Around their own box defenders fight for everything.
                let reach = if going || dist(bp, own) < 22.0 { CONTROL_REACH() } else { AWARE_REACH() };
                if d > reach {
                    continue;
                }
                if d > BODY_REACH() {
                    match self.foot_in_time(i, d) {
                        Some(meet) => {
                            cands.push((i, meet));
                        }
                        None => {
                            // Went for it and it was past him.
                            self.agents[i].busy = 0.2;
                        }
                    }
                    continue;
                }
                CONTROL_REACH()
            } else {
                BODY_REACH()
            };
            if d <= reach {
                cands.push((i, d));
            }
        }
        if cands.is_empty() {
            return dive_band && self.diving_header(&near);
        }
        let (i, d) = if cands.len() == 1 {
            cands[0]
        } else {
            // Players reaching the ball together contest it; closer, quicker
            // and stronger players are likelier to come away with it.
            let weights: Vec<f64> = cands
                .iter()
                .map(|&(i, d)| {
                    // Nicking a pass in front of its man is a marker's job;
                    // keeping it is the receiver's touch.
                    let nick = self.agents[i].team != k.team && k.kind == KickKind::Pass;
                    let feet = if nick { self.attr(i, |a| a.marking) } else { self.attr(i, |a| a.first_touch) };
                    let skill = 0.4 * feet + 0.3 * self.phys_attr(i, |a| a.strength) + 0.3 * self.move_attr(i, |a| a.acceleration);
                    // A sliding blocker can be further away than the rest.
                    f64::from((1.5 - d).max(0.1) * (0.5 + skill))
                })
                .collect();
            cands[self.rng.weighted_index(&weights)]
        };
        self.touch(i, d)
    }

    /// How far `i` has read the line of the ball in flight, 0 to 1: none
    /// when he has only just picked it up, all of it once he has had time
    /// to (`READ_TIME`, quicker for a good reader of the game). The man it
    /// is played to has watched it from the boot.
    fn read_ready(&self, i: usize) -> f32 {
        let seen = self.clock - self.agents[i].react_at.max(self.kick.at);
        (seen / (READ_TIME() * (1.3 - 0.6 * self.anticipation(i)))).clamp(0.0, 1.0)
    }

    /// Whether `i`, with the ball within his reach (`d` metres), gets a foot
    /// to it before it is past him, and if so how far off him he meets it.
    /// He meets it where its line comes nearest him. The time it is in his
    /// reach (none to speak of for a ball fizzing across him at a stretch,
    /// plenty for one coming at him) and the time he has had to read its
    /// line, against the time his foot takes to get there.
    fn foot_in_time(&mut self, i: usize, d: f32) -> Option<f32> {
        let a = &self.agents[i];
        let (ox, oy) = (self.bx - a.x, self.by - a.y);
        let (rx, ry) = (self.bvx - a.vx, self.bvy - a.vy);
        let rel2 = rx * rx + ry * ry;
        let t = -(ox * rx + oy * ry) / rel2.max(1e-6);
        let meet = if t > 0.0 { ((ox + rx * t).powi(2) + (oy + ry * t).powi(2)).sqrt().min(d) } else { d };
        if meet <= BODY_REACH() {
            return Some(meet);
        }
        let r = CONTROL_REACH();
        let window = 2.0 * (r * r - meet * meet).max(0.0).sqrt() / rel2.sqrt().max(0.5);
        let ready = self.read_ready(i);
        let stretch = ((meet - BODY_REACH()) / (r - BODY_REACH())).clamp(0.0, 1.0);
        let foot = FOOT_TIME() * (1.25 - 0.5 * self.move_attr(i, |x| x.agility)) * (0.5 + stretch);
        let p = ((window + FOOT_READ() * ready) / foot.max(0.01)).clamp(0.0, 1.0);
        self.rng.chance(f64::from(p)).then_some(meet)
    }

    /// A player in an offside position when the ball was played is flagged
    /// as soon as he plays it.
    fn offside_touch(&mut self, i: usize) -> bool {
        let k = self.kick;
        if i >= 32 || self.agents[i].team != k.team {
            return false;
        }
        let bit = 1u32 << i;
        let spot = self.pos(i);
        let goal = (self.attack_goal_x(k.team), self.width() / 2.0);
        let pass_frame = if self.record { k.step / FRAME_EVERY } else { 0 };
        if k.offside & bit == 0 {
            if k.tight & bit != 0 && self.taint.is_none() {
                let held = k.held & bit != 0;
                if held && dist(spot, goal) > 28.0 {
                    // No danger yet: the flag goes up after all.
                    self.call_offside(k.team, i, spot, k.line_x, pass_frame);
                    return true;
                }
                let margin = self.tight_margin[i].max(0.01);
                self.taint = Some(Taint { team: k.team, player: i, spot, margin, line_x: k.line_x, pass_frame, held });
            }
            return false;
        }
        self.call_offside(k.team, i, spot, k.line_x, pass_frame);
        true
    }

    /// Offside against `i` of `team`: a free kick to the other side.
    pub(super) fn call_offside(&mut self, team: usize, i: usize, spot: (f32, f32), line: f32, pass_frame: u32) {
        count(8);
        self.taint = None;
        self.an.teams[team].offsides += 1;
        let goal = (self.attack_goal_x(team), self.width() / 2.0);
        let chance = dist(spot, goal) < 20.0;
        let id = self.agents[i].player.id;
        // Credit a disciplined defensive line step-up when playing a high line.
        let def_team = 1 - team;
        if self.instr(def_team).engagement >= 60 && self.rng.chance(0.35) {
            if let Some(leader) = self
                .on_pitch(def_team)
                .into_iter()
                .filter(|&d| matches!(self.agents[d].slot.position, CB | LB | RB))
                .max_by(|&a, &b| self.attr(a, |x| x.positioning).total_cmp(&self.attr(b, |x| x.positioning)))
            {
                let lid = self.agents[leader].player.id;
                self.push_note(def_team, NoteKind::OffsideTrap { line_leader: lid, caught: id });
            }
        }
        self.push_note(team, NoteKind::Offside { player: id, chance, line, pass_frame });
        self.begin_restart(RestartKind::FreeKick, 1 - team, spot, None, 18.0);
        self.place_for_restart();
    }

    /// How likely `i` is to fail to kill the ball `b` arriving `d` metres
    /// from him, and how likely a touch that is not clean gets away from
    /// him. How hard the ball is to kill: its pace onto him (a firm pass is
    /// easy for a professional, a fizzed one is not), whether he has it in
    /// front of him or it comes across him or over his shoulder, and its
    /// height. The same odds price a first-time pass, which has to meet the
    /// same ball (`first_time_look`).
    pub(super) fn touch_risk(&self, i: usize, b: &BallBody, d: f32) -> (f32, f32) {
        let a = &self.agents[i];
        let rel = ((b.vx - a.vx).powi(2) + (b.vy - a.vy).powi(2)).sqrt();
        let skill = 0.7 * self.attr(i, |x| x.first_touch) + 0.3 * self.attr_or(i, |x| x.technique, |x| x.first_touch);
        let bs = b.vx.hypot(b.vy);
        let facing = if bs > 0.5 { (-(b.vx * a.hx + b.vy * a.hy) / bs).clamp(-1.0, 1.0) } else { 1.0 };
        let pace = (rel / 18.0).powi(2).min(2.5);
        let awkward = TOUCH_AWKWARD() * (1.0 - facing) * 0.5 * (0.5 + pace);
        let pressed = self.marked_pressure(i, 2.0).min(2.0);
        // Met at a stretch, a leg out, it is a poke more than a touch.
        let stretch = ((d - BODY_REACH()) / (CONTROL_REACH() - BODY_REACH())).clamp(0.0, 1.0);
        let mut miss = TOUCH_ERROR() * (1.0 - skill) * (pace + awkward) + 0.05 * pressed + 0.12 * (b.z / HEAD_LOW()) + TOUCH_STRETCH() * stretch;
        // Now and then it comes onto his weaker foot.
        miss *= self.foot_cost(i);
        if matches!(self.cond.weather, Weather::Rain | Weather::Snow) {
            miss += 0.03;
        }
        // A bobbly or heavy pitch makes the ball harder to kill.
        miss += PITCH_TOUCH() * self.pitch_gap();
        let loose = (TOUCH_LOOSE() + 0.35 * pressed + 0.4 * (b.z / HEAD_LOW()) + LOOSE_STRETCH() * stretch).clamp(0.0, 1.0);
        (miss, loose)
    }

    /// A player gets something on a ball on the ground or below head height.
    fn touch(&mut self, i: usize, d: f32) -> bool {
        let team = self.agents[i].team;
        let k = self.kick;
        if self.offside_touch(i) {
            return true;
        }
        let b = self.body();
        let v = b.speed3();
        let theirs = k.team != team;
        let shot = k.kind == KickKind::Shot && self.shot.is_some();
        // A ball hit hard at an opponent strikes him, or the leg he sticks
        // out, and comes off him; only a man who has read it all the way,
        // has it coming at him and takes it on his body can kill it (his
        // touch, below). Whether his leg got there at all was settled by
        // `foot_in_time`; a shot, or a cross charged down as it leaves the
        // boot, is a lunge against the kicker.
        let lunge = shot || (k.kind == KickKind::Cross && !k.settled && self.clock - k.at < 0.6);
        let hard = theirs && v > 13.0 && k.kind != KickKind::Touch && !shot && {
            let a = &self.agents[i];
            let bs = b.vx.hypot(b.vy).max(0.5);
            let at_him = -(b.vx * a.hx + b.vy * a.hy) / bs;
            !(self.read_ready(i) >= 1.0 && at_him > 0.5 && d <= BODY_REACH())
        };
        if (shot && theirs) || hard {
            if lunge && d > BODY_REACH() {
                let brave = if shot { 0.2 * self.attr(i, |a| a.bravery) } else { 0.0 };
                let p = (0.22 + 0.35 * self.anticipation(i) + brave) * if shot { BLOCK_RATE() } else { 1.0 };
                if !self.rng.chance(f64::from(p)) {
                    // Lunged and missed.
                    self.agents[i].busy = 0.2;
                    return false;
                }
            }
            if shot && theirs && self.agents[i].slot.position != GK {
                let own_goal = self.goal_centre(1 - team);
                if dist(self.pos(i), own_goal) < 3.6 && self.shot.is_some_and(|s| self.would_score(b, s.team)) {
                    let did = self.agents[i].player.id;
                    self.agents[i].stats.rating += 0.35;
                    self.push_note(team, NoteKind::GoalLineClearance { defender: did });
                }
            }
            self.deflect(i);
            return true;
        }
        // A first-time finish from a ball played across goal.
        let goal = self.goal_centre(team);
        if !theirs && k.kicker != i && k.kind != KickKind::Shot && self.agents[i].slot.position != GK && dist(self.pos(i), goal) < 15.0 {
            let xg = self.shot_xg(i);
            let keen = self.has(i, PlayerTrait::TriesFirstTimeShots);
            let (bar, p) = if keen { (0.05, 0.85) } else { (0.11, 0.55) };
            if xg >= bar && self.rng.chance(p) {
                self.settle_kick(Some(i));
                self.last_touch = i;
                self.record_touch(i);
                self.set_possession(team);
                self.first_time = true;
                count(17);
                count(0);
                self.shoot(i, false);
                return true;
            }
        }
        // A first-time pass on a team-mate's ground ball: a choice he makes
        // as it arrives, against controlling it first (`first_time_look`).
        if !theirs
            && k.kicker != i
            && matches!(k.kind, KickKind::Pass | KickKind::Touch)
            && self.agents[i].slot.position != GK
            && b.z < 0.72
            && self.first_time_look(i, &b, d)
        {
            return true;
        }
        let a = &self.agents[i];
        let rel = ((b.vx - a.vx).powi(2) + (b.vy - a.vy).powi(2)).sqrt();
        let (miss, loose) = self.touch_risk(i, &b, d);
        let p = (1.0 - miss).clamp(0.35, 0.995);
        if self.rng.chance(f64::from(p)) {
            self.give_ball(i);
            return true;
        }
        // Not clean. Mostly it is a heavy touch he keeps: the ball a yard
        // off him while he gets it back under control. It gets away from
        // him when a man is on him, when it is in the air, or when he met
        // it at a stretch (`touch_risk`).
        if !self.rng.chance(f64::from(loose)) {
            count(21);
            self.give_ball(i);
            self.touch_loose = HEAVY_LOOSE();
            self.decision_timer = self.decision_timer.max(0.5);
            return true;
        }
        // A heavy touch: the ball gets away from him.
        count(18);
        if TRACE.load(std::sync::atomic::Ordering::Relaxed) {
            eprintln!("  {:.1} HEAVY", self.clock);
        }
        self.settle_kick(Some(i));
        let dir = if team == 0 { 1.0f32 } else { -1.0 };
        let a = &self.agents[i];
        let ang = (a.hy * 0.6).atan2(a.hx * 0.6 + dir * 0.4) + self.rng.normal(0.0, 0.9) as f32;
        let sp = 3.0 + 4.0 * self.rng.f64() as f32 + 0.15 * rel;
        self.agents[i].busy = 0.35;
        self.loose_ball(Some(i), (sp * ang.cos(), sp * ang.sin(), 0.0));
        true
    }

    /// Sets the ball free with a velocity after a touch that was not a
    /// deliberate kick.
    fn loose_ball(&mut self, by: Option<usize>, vel: (f32, f32, f32)) {
        self.bspin = Default::default();
        if let Some(i) = by {
            self.mark_move(i, MoveKind::Touch, None);
        }
        self.ball = Ball::Free;
        self.bvx = vel.0;
        self.bvy = vel.1;
        self.bvz = vel.2;
        if let Some(i) = by {
            self.last_touch = i;
            let team = self.agents[i].team;
            self.kick = Kick {
                kind: KickKind::Touch,
                kicker: i,
                team,
                from: (self.bx, self.by),
                at: self.clock,
                to: None,
                target: (self.bx, self.by),
                offside: 0,
                tight: 0,
                held: 0,
                settled: true,
                air: 0,
                line_x: self.length() / 2.0,
                step: self.step,
                from_throw: false,
                headed: false,
            };
        } else {
            self.kick.kind = KickKind::Touch;
            self.kick.settled = true;
            self.kick.offside = 0;
            self.kick.tight = 0;
            self.kick.held = 0;
            self.kick.to = None;
            self.kick.at = self.clock - 5.0;
            self.kick.from_throw = false;
            self.kick.headed = false;
        }
        self.guard = None;
        self.dead_ball = false;
        self.throw = false;
        self.headed_kick = false;
        self.restart_taker = None;
        self.claim = None;
        self.dribble_target = None;
        self.refresh_path();
        self.wake(0.2);
    }

    /// The ball strikes a player and comes off him. His body is a rounded
    /// post to it: struck square, the ball comes back off him; struck on
    /// the side, it glances on, wide of where it was going and keeping much
    /// of its pace. Where across him it hits is anyone's guess.
    fn deflect(&mut self, i: usize) {
        let team = self.agents[i].team;
        let blocking = self.shot.is_some_and(|s| s.team != team);
        if let Some(s) = self.shot.as_mut().filter(|s| s.team != team) {
            // The shot is not over: if it goes in off him it is still the
            // shooter's goal, as it would be in any match report.
            s.blocked = true;
            self.agents[i].stats.rating += 0.06;
        }
        count(19);
        if TRACE.load(std::sync::atomic::Ordering::Relaxed) {
            eprintln!("  {:.1} DEFLECT", self.clock);
        }
        self.settle_kick(Some(i));
        let b = self.body();
        let (out, region) = self.block_rebound(i, b);
        self.agents[i].busy = 0.3;
        self.loose_ball(Some(i), (out.vx, out.vy, out.vz));
        self.apply_spin(out.spin);
        if self.record {
            if let Some(m) = self.moves.last_mut() {
                m.surface = Some(region);
                m.speed = Some(b.speed3().round() as u8);
            }
        }
        // The keeper has to react again to a shot that has changed course,
        // unless he is already on his way down.
        let set = self.keeper(team).is_some_and(|k| !self.diving(k) && self.agents[k].busy <= 0.0);
        if blocking && set {
            self.keeper_reacts(team, false);
        }
    }

    /// The ball at head height among players.
    fn aerial_contact(&mut self, near: &[(usize, f32)]) -> bool {
        let z = self.bz;
        let k = self.kick;
        // A ball only just played is still on its way up or past.
        if self.clock - k.at < 0.6 {
            return false;
        }
        let up: Vec<usize> = near
            .iter()
            .filter(|&&(i, d)| d < 1.2 && self.clock >= self.agents[i].react_at && z <= self.head_reach(i) && !self.keeper_in_box(i))
            .map(|&(i, _)| i)
            .collect();
        if up.is_empty() {
            return false;
        }
        let bp = self.ball_pos();
        let contested = up.iter().any(|&i| self.agents[i].team == 0) && up.iter().any(|&i| self.agents[i].team == 1);
        if !contested {
            // Alone under it: bring it down, unless there is a reason to
            // head it.
            let team = self.agents[up[0]].team;
            let opp_close = self.on_pitch(1 - team).into_iter().any(|o| dist(self.pos(o), bp) < 3.0);
            let chance = k.kind == KickKind::Cross && k.team == team && dist(bp, self.goal_centre(team)) < 16.0;
            if !(opp_close || chance || self.in_box(team, bp)) {
                return false;
            }
        }
        let winner = if k.kind == KickKind::Cross {
            self.cross_duel(&up)
        } else {
            let weights: Vec<f64> = up.iter().map(|&i| f64::from(self.aerial(i).max(0.05))).collect();
            Some(up[self.rng.weighted_index(&weights)])
        };
        let Some(w) = winner else { return false };
        if self.offside_touch(w) {
            return true;
        }
        if contested {
            let wt = self.agents[w].team;
            let wid = self.agents[w].player.id;
            self.an.player(wid, wt as u8).aerials_won += 1;
            if let Some(&loser) = up.iter().filter(|&&i| self.agents[i].team != wt).max_by(|&&a, &&b| self.aerial(a).total_cmp(&self.aerial(b))) {
                let lid = self.agents[loser].player.id;
                let lt = self.agents[loser].team as u8;
                self.an.player(lid, lt).aerials_lost += 1;
                self.mark_move(loser, MoveKind::Jump, Some(w));
            }
        }
        count(20);
        if TRACE.load(std::sync::atomic::Ordering::Relaxed) {
            eprintln!("  {:.1} HEADER", self.clock);
        }
        count(match k.kind {
            KickKind::Pass => 35,
            KickKind::Cross => 36,
            KickKind::Clear => 37,
            KickKind::Touch => 38,
            KickKind::Shot => 39,
        });
        self.head(w);
        true
    }

    /// A ball between knee and head height flashing across the box, out of
    /// reach of anyone's feet: an attacker near goal throws himself at it
    /// to head it in, a defender in his own box to head it away. How far a
    /// player will launch himself goes with his bravery; whether he meets
    /// it cleanly with how far he has to stretch and his heading. Either
    /// way he ends up on the ground for a moment.
    fn diving_header(&mut self, near: &[(usize, f32)]) -> bool {
        let k = self.kick;
        if !matches!(k.kind, KickKind::Cross | KickKind::Pass | KickKind::Clear) || self.clock - k.at < 0.35 {
            return false;
        }
        // Only a ball driven or whipped across: a slow one he can wait for
        // and chest or knee down.
        let v2 = self.bvx * self.bvx + self.bvy * self.bvy;
        if v2 < 8.0 * 8.0 {
            return false;
        }
        let bp = self.ball_pos();
        let mut divers: Vec<(usize, f32, f32)> = Vec::new();
        for &(i, d) in near {
            let a = &self.agents[i];
            if i == k.kicker || a.slot.position == GK || self.clock < a.react_at || a.busy > 0.0 {
                continue;
            }
            // He goes at the last moment, as the ball comes level with him:
            // until then he can still get across to it on his feet.
            let (rx, ry) = (a.x - bp.0, a.y - bp.1);
            let t = (rx * self.bvx + ry * self.bvy) / v2;
            if !(-DT..=DT).contains(&t) {
                continue;
            }
            let team = a.team;
            let worth = if team == k.team {
                // Only for a real chance on goal: anywhere else he lets it go.
                k.kind != KickKind::Clear && dist(bp, self.goal_centre(team)) < 12.0 && self.xg_stat(i, true, false) >= 0.06
            } else {
                // Across the face of his own goal, where it can't be left.
                dist(bp, self.goal_centre(1 - team)) < 14.0
            };
            if !worth {
                continue;
            }
            let reach = CONTROL_REACH() + DIVE_REACH() * (0.4 + 0.6 * self.attr(i, |x| x.bravery));
            if d <= reach {
                divers.push((i, d, reach));
            }
        }
        if divers.is_empty() {
            return false;
        }
        let weights: Vec<f64> = divers.iter().map(|&(i, d, _)| f64::from((2.6 - d).max(0.1) * (0.5 + self.aerial(i)))).collect();
        let (w, d, reach) = divers[self.rng.weighted_index(&weights)];
        count(40);
        // Full stretch makes it a lunge; the ball right on him an easy nod.
        let stretch = ((d - CONTROL_REACH()) / (reach - CONTROL_REACH()).max(0.1)).clamp(0.0, 1.0);
        let heading = self.attr(w, |x| x.heading);
        let p = (0.95 - 0.5 * stretch) * (0.7 + 0.3 * heading);
        let down = DIVE_DOWN() * (1.2 - 0.4 * self.move_attr(w, |x| x.agility));
        let wid = self.agents[w].player.id;
        let wt = self.agents[w].team;
        self.push_note(wt, NoteKind::DivingHeader { player: wid });
        if !self.rng.chance(f64::from(p)) {
            // Went for it and missed: the ball flies on past him.
            self.agents[w].busy = down;
            return false;
        }
        count(41);
        count(if wt == k.team { 42 } else { 43 });
        if self.offside_touch(w) {
            return true;
        }
        self.head(w);
        self.agents[w].busy = self.agents[w].busy.max(down);
        true
    }

    /// Who wins a cross in the air, from the routine, the marking and the
    /// numbers each side has around the ball.
    fn cross_duel(&mut self, up: &[usize]) -> Option<usize> {
        let team = self.kick.team;
        let p = self.ball_pos();
        let sp = self.set_piece.take().filter(|s| s.team == team);
        let style = self.instr(team).cross_style;
        let routine = sp.and_then(|s| self.sheets[team].set_pieces.routine(s.kind, s.right).cloned());
        let attackers: Vec<usize> = up.iter().copied().filter(|&i| self.agents[i].team == team).collect();
        let defenders: Vec<usize> = up.iter().copied().filter(|&i| self.agents[i].team != team).collect();
        let around =
            |e: &Self, t: usize| -> Vec<usize> { e.on_pitch(t).into_iter().filter(|&i| dist(e.pos(i), p) < 7.0 && e.agents[i].slot.position != GK).collect() };
        let (att_near, def_near) = (around(self, team), around(self, 1 - team));
        // Routine jobs: the target and the runner to the delivery spot win
        // more headers; blockers get in the defenders' way.
        let task = |e: &Self, i: usize| routine.as_ref().and_then(|r| r.job(e.agents[i].k)).map(|j| j.task).unwrap_or(Task::Auto);
        // A side not drilled in its routines gets less from them.
        let drilled = 0.5 + 0.5 * self.sheets[team].drill.set_pieces;
        let bonus = |e: &Self, i: usize| -> f32 {
            let raw = match (task(e, i), sp.map(|s| s.delivery)) {
                (Task::Target, _) => 1.2,
                (Task::NearPost, Some(Delivery::NearPost)) | (Task::FarPost, Some(Delivery::FarPost)) => 1.12,
                _ => 1.0,
            };
            1.0 + (raw - 1.0) * drilled
        };
        let blockers = att_near.iter().filter(|&&i| task(self, i) == Task::Blocker).count() as i32;
        // Dummy runs drag markers away from the real target.
        let decoys = att_near.iter().filter(|&&i| task(self, i) == Task::Decoy).count() as i32;
        let best_att = attackers.iter().copied().max_by(|&a, &b| (self.aerial(a) * bonus(self, a)).total_cmp(&(self.aerial(b) * bonus(self, b))));
        let best_def = defenders.iter().copied().max_by(|&a, &b| self.aerial(a).total_cmp(&self.aerial(b)));
        // How the defenders mark: zones cover space, men cover the runners.
        let marking = match sp.map(|s| s.kind) {
            Some(RoutineKind::FreeKick) => self.sheets[1 - team].set_pieces.free_kick_marking,
            Some(_) => self.sheets[1 - team].set_pieces.corner_marking,
            None => Marking::Mixed,
        };
        let (att_k, mut def_k, def_mult) = match marking {
            Marking::Mixed => (0.1, 0.12, 1.0),
            Marking::Zonal => (0.1, 0.16, 0.95),
            Marking::Man => (0.06, 0.08, 1.04),
        };
        if self.instr(1 - team).cross_engagement == CrossEngagement::Invite {
            def_k += 0.03;
        }
        let def_adv = &self.instr(1 - team).advanced;
        if def_adv.track_runners {
            def_k += 0.02;
        }
        if def_adv.defend_zone == DefendZone::Box {
            def_k += 0.02;
        }
        // A bigger wall leaves fewer players to defend a crossed free kick.
        let wall = self.sheets[1 - team].set_pieces.wall;
        if sp.is_some_and(|s| s.kind == RoutineKind::FreeKick) && wall != 0 {
            def_k -= 0.01 * (f32::from(wall) - 4.0);
        }
        let decoy_mult = if marking == Marking::Man { 0.94f32 } else { 0.96 };
        let (att_style, def_style) = match style {
            CrossStyle::Floated => (1.06, 1.0),
            CrossStyle::Whipped => (1.0, 0.97),
            _ => (1.0, 1.0),
        };
        // A cross from open play put on a man's head with pace and curl
        // onto his run is easier to attack than one hung up for the
        // defenders to read.
        let delivery = if sp.is_none() && self.agents[self.kick.kicker].team == team { 0.8 + 0.35 * self.attr(self.kick.kicker, |a| a.crossing) } else { 1.0 };
        let mut att_score = best_att.map(|a| self.aerial(a) * bonus(self, a) * att_style * delivery * (1.0 + att_k * att_near.len() as f32)).unwrap_or(0.0);
        // The defender told to pick up the best header.
        if let (Some(a), Some(_)) = (best_att, sp) {
            let aid = self.agents[a].player.id;
            let marker = self.sheets[1 - team]
                .set_pieces
                .assignments
                .iter()
                .find(|j| j.player == aid)
                .and_then(|j| self.on_pitch(1 - team).into_iter().find(|&d| self.agents[d].k == usize::from(j.slot)));
            if let Some(m) = marker {
                att_score *= (0.85 + 0.3 * (self.aerial(a) - self.aerial(m))).clamp(0.6, 1.1);
            }
        }
        let def_score = best_def
            .map(|d| self.aerial(d) * def_mult * def_style * 0.93f32.powi(blockers) * decoy_mult.powi(decoys) * (1.0 + def_k * def_near.len() as f32))
            .unwrap_or(0.0);
        let total = att_score + def_score;
        if total <= 0.0 {
            return None;
        }
        if self.rng.chance(f64::from(att_score / total)) {
            best_att
        } else {
            best_def
        }
    }

    /// A header: at goal, clear, or on to a teammate.
    fn head(&mut self, w: usize) {
        self.mark_move(w, MoveKind::Header, None);
        self.spend_action_energy(w, 0.9);
        let team = self.agents[w].team;
        let k = self.kick;
        self.settle_kick(Some(w));
        self.record_touch(w);
        self.last_touch = w;
        let bp = self.ball_pos();
        let goal = self.goal_centre(team);
        let heading = self.attr(w, |a| a.heading);
        let dg = dist(bp, goal);
        if dg < 16.0 {
            // At goal, or back across it to a teammate in a better spot:
            // a knock-down is worth it only when his chance, times the
            // chance of finding him, beats the header's.
            let hx = self.header_xg(w);
            let decisions = self.attr(w, |a| a.decisions);
            let reach = 0.45 + 0.35 * heading;
            let option = self
                .on_pitch(team)
                .into_iter()
                .filter(|&m| m != w && self.agents[m].slot.position != GK && dist(self.pos(m), bp) < 9.0 && dist(self.pos(m), goal) < 14.0)
                .map(|m| (m, self.shot_xg(m) * reach))
                .max_by(|a, b| a.1.total_cmp(&b.1).then(b.0.cmp(&a.0)));
            if let Some((m, v)) = option {
                let near_post = self.set_piece.is_some_and(|sp| sp.delivery == Delivery::NearPost)
                    || (bp.1 - goal.1).abs() > 2.2;
                let seen = v * (1.0 + self.rng.normal(0.0, f64::from(0.3 * (1.1 - decisions))) as f32);
                let threshold = if near_post { hx * 0.9 } else { hx * 1.25 };
                if seen > threshold {
                    self.set_possession(team);
                    let mp = self.pos(m);
                    let ang = (mp.1 - bp.1).atan2(mp.0 - bp.0) + self.rng.normal(0.0, f64::from(0.4 - 0.28 * heading)) as f32;
                    let sp = (dist(mp, bp) * 0.85).clamp(4.0, 9.0);
                    self.stats[team].passes += 1;
                    let pid = self.agents[w].player.id;
                    let mid = self.agents[m].player.id;
                    if near_post {
                        self.push_note(team, NoteKind::NearPostFlick { flicker: pid, target: mid });
                    }
                    self.an.player(pid, team as u8).passes += 1;
                    self.headed_kick = true;
                    self.launch(w, (sp * ang.cos(), sp * ang.sin(), -1.0), KickKind::Pass, Some(m), mp);
                    return;
                }
            }
            if dg < 11.5 || hx > 0.035 {
                self.set_possession(team);
                count(1);
                self.shoot(w, true);
                return;
            }
        }
        let own = (self.own_goal_x(team), self.width() / 2.0);
        if dist(bp, own) < 32.0 {
            // Up and away.
            if k.team != team {
                self.agents[w].stats.rating += 0.05;
                self.record_action(w, ActionKind::Clearance);
            }
            let for_corners = k.kind == KickKind::Cross && k.team != team && self.instr(k.team).advanced.play_for_set_pieces;
            let behind = self.in_box(team, bp) && self.rng.chance(if for_corners { 0.3 } else { 0.1 });
            let (ang, sp) = if behind {
                let side = if bp.1 >= own.1 { 1.0 } else { -1.0 };
                (((own.1 + side * 12.0) - bp.1).atan2(own.0 - bp.0), 8.0)
            } else {
                // A good header of the ball sends it up and out to the side;
                // a poor one glances it anywhere, often back into the box.
                let sd = 0.3 + 0.5 * (1.0 - heading);
                ((bp.1 - own.1).atan2(bp.0 - own.0) + self.rng.normal(0.0, f64::from(sd)) as f32, 9.0 + 6.0 * heading)
            };
            let vz = self.rng.uniform(3.0, 6.0) as f32;
            self.headed_kick = true;
            self.launch(w, (sp * ang.cos(), sp * ang.sin(), vz), KickKind::Clear, None, bp);
            return;
        }
        // Nod it on to a teammate.
        let mate = self.on_pitch(team).into_iter().filter(|&m| m != w && dist(self.pos(m), bp) < 14.0).min_by(|&a, &b| {
            let fa = dist(self.pos(a), bp) - 8.0 * self.to_frac(team, self.agents[a].x);
            let fb = dist(self.pos(b), bp) - 8.0 * self.to_frac(team, self.agents[b].x);
            fa.total_cmp(&fb)
        });
        match mate {
            Some(m) => {
                self.set_possession(team);
                let mp = self.pos(m);
                let ang = (mp.1 - bp.1).atan2(mp.0 - bp.0) + self.rng.normal(0.0, f64::from(0.45 - 0.3 * heading)) as f32;
                let sp = (dist(mp, bp) * 0.9).clamp(5.0, 11.0);
                self.stats[team].passes += 1;
                let pid = self.agents[w].player.id;
                self.an.player(pid, team as u8).passes += 1;
                self.headed_kick = true;
                self.launch(w, (sp * ang.cos(), sp * ang.sin(), -1.5), KickKind::Pass, Some(m), mp);
            }
            None => {
                let dir = if team == 0 { 0.0f32 } else { std::f32::consts::PI };
                let ang = dir + self.rng.normal(0.0, 0.6) as f32;
                self.headed_kick = true;
                self.launch(w, (8.0 * ang.cos(), 8.0 * ang.sin(), 3.0), KickKind::Clear, None, bp);
            }
        }
    }

    // ----- the goalkeeper ------------------------------------------------------------

    fn diving(&self, k: usize) -> bool {
        self.agents[k].dive.is_some() && self.clock >= self.agents[k].dive_at
    }

    fn glove(&mut self, k: usize, save: Save) {
        if !self.record {
            return;
        }
        let v = self.body().speed3();
        self.mark_move(k, MoveKind::KeeperTouch, None);
        if let Some(m) = self.moves.last_mut() {
            m.save = Some(save);
            m.surface = Some(Surface::Glove);
            m.speed = Some(v.round() as u8);
        }
    }

    fn secure(&mut self, k: usize, save: Save) {
        self.glove(k, save);
        let z = self.bz;
        self.give_ball(k);
        self.bz = z;
        self.carry.hands = true;
    }

    fn recover_keeper(&mut self, k: usize, floor: bool) {
        let agility = self.move_attr(k, |a| a.agility);
        let delay = if floor { 0.98 - 0.49 * agility } else { 0.42 - 0.22 * agility };
        let a = &mut self.agents[k];
        a.dive = None;
        a.busy = delay;
        a.recover_at = self.clock + delay;
        a.vx *= 0.38;
        a.vy *= 0.38;
    }

    /// The keeper's hands. True when the ball's flight ended or changed.
    fn keeper_contact(&mut self, k: usize) -> bool {
        let team = self.agents[k].team;
        let kick = self.kick;
        let diving = self.diving(k);
        if !self.in_box(team, self.pos(k)) || (self.agents[k].busy > 0.0 && !diving) {
            return false;
        }
        // A deliberate foot pass or throw-in from a teammate has to be played
        // with the feet (a headed pass may be handled).
        if kick.team == team && kick.kicker != k && (kick.from_throw || (kick.kind == KickKind::Pass && !kick.headed)) {
            return false;
        }
        if self.restart_taker == Some(k) || (kick.kicker == k && self.clock - kick.at < 0.9) {
            return false;
        }
        let b = self.body();
        let d = dist(self.pos(k), (b.x, b.y));
        let top = 2.3 + 0.5 * self.attr(k, |a| a.aerial_reach);
        let style = self.agents[k].save_style;
        let floor = diving && !matches!(style, Save::Set | Save::Step);
        let mut reach = if diving {
            match style {
                Save::Spread if b.z < 1.15 => 1.26,
                Save::Set | Save::Step => 0.96,
                Save::High if b.z < 0.6 => 0.74,
                Save::Collapse if b.z > 1.5 => 0.7,
                _ => 1.15,
            }
        } else {
            0.9
        };
        if b.z > top {
            return false;
        }
        if diving && b.z > 1.9 {
            reach *= 0.8;
        }
        // Quick hands get further across in the time the ball gives him.
        if self.shot.is_some_and(|s| s.team != team) {
            reach *= 0.84 + 0.2 * self.attr(k, |a| a.reflexes);
        }
        if d > reach {
            return false;
        }
        let v = b.speed3();
        let held = if b.z < 0.45 {
            Save::Smother
        } else if b.z > 1.6 {
            Save::Claim
        } else {
            Save::Catch
        };
        let shot = self.shot.is_some_and(|s| s.team != team);
        if v < 7.0 && !shot {
            self.secure(k, held);
            self.decision_timer = 2.0 + 2.0 * self.rng.f64() as f32;
            return true;
        }
        let handling = self.attr(k, |a| a.handling);
        let reflexes = self.attr(k, |a| a.reflexes);
        // How far he has to stretch is how far from him the ball passes,
        // not how far off it is when it first comes within reach: a shot
        // straight at him is in reach a metre before it gets to him.
        let kp = self.pos(k);
        let (rx, ry) = (kp.0 - b.x, kp.1 - b.y);
        let vh = b.vx.hypot(b.vy);
        let pass_by = if vh > 1.0 && rx * b.vx + ry * b.vy > 0.0 { ((rx * b.vy - ry * b.vx) / vh).abs() } else { d };
        let stretch = pass_by / reach;
        if shot {
            let stop = (SAVE_BASE() - SAVE_STRETCH() * stretch.powf(2.5) - 0.012 * (v - 18.0).max(0.0)) * (0.8 + 0.25 * (0.5 * handling + 0.5 * reflexes));
            if !self.rng.chance(f64::from(stop.clamp(0.1, 0.98))) {
                // Gets a hand to it and no more: it loses its pace and
                // may go anywhere, the net included.
                self.bvx *= 0.6;
                self.bvy = self.bvy * 0.6 + self.rng.normal(0.0, 3.0) as f32;
                self.bvz = self.bvz * 0.6 + self.rng.uniform(0.0, 2.5) as f32;
                self.last_touch = k;
                self.restart_taker = None;
                self.kick.from_throw = false;
                self.glove(k, Save::Tip);
                self.recover_keeper(k, floor);
                self.refresh_path();
                return false;
            }
            // One he turns away that was going wide anyway is no save.
            let heading_in = self.shot.is_some_and(|s| self.would_score(b, s.team));
            if let Some(pt) = self.pending_panenka.take() {
                let tid = self.agents[pt].player.id;
                self.push_note(1 - team, NoteKind::Panenka { taker: tid, scored: false });
            }
            if heading_in {
                if self.clock - self.last_save_at[team] <= 5.5 {
                    let kid = self.agents[k].player.id;
                    self.agents[k].stats.rating += 0.3;
                    self.push_note(team, NoteKind::DoubleSave { keeper: kid });
                }
                self.last_save_at[team] = self.clock;
            }
            self.settle_shot(if heading_in { ShotEnd::Saved(k) } else { ShotEnd::Off });
        } else if kick.team != team {
            self.agents[k].stats.rating += 0.05;
        }
        self.settle_kick(Some(k));
        let wet = if matches!(self.cond.weather, Weather::Rain | Weather::Snow) { 0.1 } else { 0.0 };
        let crowd = self.on_pitch(1 - team).into_iter().filter(|&o| dist(self.pos(o), (b.x, b.y)) < 2.0).count() as f32;
        // Bodies around him knock a ball out of his hands; a keeper who
        // commands his area takes it through them.
        let command = self.attr_or(k, |a| a.command_of_area, |a| a.aerial_reach);
        let mut hold = 0.2 + 0.65 * handling - 0.018 * (v - 12.0).max(0.0) - 0.25 * stretch - wet - (0.124 - 0.08 * command) * crowd + if shot { 0.0 } else { 0.25 };
        let punchy = self.has(k, PlayerTrait::PunchesRatherThanCatches) || self.agents[k].player.attributes.tendency_to_punch > 70;
        if punchy {
            hold *= 0.5;
        }
        self.agents[k].dive = None;
        if self.rng.chance(f64::from(hold.clamp(0.03, 0.97))) {
            self.secure(k, held);
            self.decision_timer = 2.0 + 3.0 * self.rng.f64() as f32;
            return true;
        }
        // Parried or punched.
        let out = if team == 0 { 1.0f32 } else { -1.0 };
        let own_y = self.width() / 2.0;
        // A keeper with safe hands turns it round the post; one without
        // spills it back out in front of him.
        let safe = 0.45 * (handling - 0.8);
        let vel = if shot && self.rng.chance(f64::from((0.45 + 0.35 * stretch + safe).clamp(0.05, 0.95))) {
            // Turned round the post.
            let side = if b.y >= own_y { 1.0 } else { -1.0 };
            let sp = 5.0 + 0.25 * v;
            (-out * sp * 0.45, side * sp * 0.9, 1.0)
        } else if shot {
            let a = self.rng.uniform(-1.25, 1.25) as f32;
            let sp = 4.0 + 0.3 * v;
            (out * sp * a.cos(), sp * a.sin(), self.rng.uniform(1.0, 4.0) as f32)
        } else {
            let a = self.rng.uniform(-0.9, 0.9) as f32;
            let sp = 11.0 + 5.0 * self.rng.f64() as f32;
            (out * sp * a.cos(), sp * a.sin(), 6.0)
        };
        self.glove(
            k,
            if !shot {
                Save::Punch
            } else if vel.0 * out < 0. {
                Save::Tip
            } else {
                Save::Parry
            },
        );
        self.recover_keeper(k, floor);
        self.loose_ball(Some(k), vel);
        true
    }

    /// Where the ball's path crosses a goal line between the posts and
    /// under the bar, if it does: the side whose goal it is, and how many
    /// seconds from now, and where along the line.
    pub(super) fn path_into_goal(&self) -> Option<(usize, f32, f32)> {
        let now = self.clock - self.path_at;
        let mid = self.width() / 2.0;
        let mut prev: Option<&PathPoint> = None;
        for p in self.path.iter().filter(|p| p.t >= now) {
            if let Some(q) = prev {
                for d in 0..2 {
                    let gx = self.own_goal_x(d);
                    if (q.x - gx) * (p.x - gx) <= 0.0 && (p.x - q.x).abs() > 1e-6 {
                        let f = (gx - q.x) / (p.x - q.x);
                        let (y, z) = (q.y + (p.y - q.y) * f, q.z + (p.z - q.z) * f);
                        if (y - mid).abs() < GOAL_WIDTH / 2.0 && z < GOAL_HEIGHT {
                            return Some((d, q.t + (p.t - q.t) * f - now, y));
                        }
                        return None;
                    }
                }
            }
            prev = Some(p);
        }
        None
    }

    /// A ball on its way into the net that nobody shot (a clearance or a
    /// cross that carries on, a pass or a touch that runs in): the keeper
    /// deals with it as he would with a shot. One he has time to run to,
    /// he goes and collects; one that is on him, he saves.
    fn guard_goal(&mut self) {
        if self.shot.is_some() || self.guard_at == self.path_at {
            return;
        }
        self.guard_at = self.path_at;
        let Some((d, t, _)) = self.path_into_goal() else { return };
        let Some(k) = self.keeper(d) else { return };
        let mine = self.kick.kicker == k && self.clock - self.kick.at < 0.9;
        if mine || self.agents[k].dive.is_some() || self.agents[k].busy > 0.0 {
            return;
        }
        if t < 1.5 {
            self.keeper_reacts(d, false);
        }
    }

    /// The keeper sees a shot coming and goes for it.
    fn keeper_reacts(&mut self, team: usize, penalty: bool) {
        let Some(k) = self.keeper(team) else { return };
        let mut kx = self.agents[k].x;
        let from_x = self.bx;
        let now = self.clock - self.path_at;
        // Where the ball passes the keeper's depth.
        let mut hit: Option<(f32, f32, f32)> = None;
        let mut prev = (now, from_x, self.by, self.bz);
        for p in self.path.iter().filter(|p| p.t >= now) {
            if (p.x - kx) * (from_x - kx) <= 0. {
                let f = if (p.x - prev.1).abs() > 1e-5 { ((kx - prev.1) / (p.x - prev.1)).clamp(0., 1.) } else { 1. };
                hit = Some((prev.0 + (p.t - prev.0) * f - now, prev.2 + (p.y - prev.2) * f, prev.3 + (p.z - prev.3) * f));
                break;
            }
            prev = (p.t, p.x, p.y, p.z);
        }
        let going_in = self.path_into_goal().filter(|g| g.0 == team);
        if hit.is_none() && !penalty {
            // Already goal-side of him (a ball across the face of goal):
            // he goes for where it crosses the line.
            if let Some((_, tc, yc)) = going_in {
                kx = self.own_goal_x(team) + if team == 0 { 0.3 } else { -0.3 };
                hit = Some((tc, yc, 0.0));
            }
        }
        let Some((mut t, mut y, mut z)) = hit else { return };
        let mid = self.width() / 2.0;
        let top = 2.3 + 0.5 * self.attr(k, |a| a.aerial_reach);
        if !penalty && z > top && going_in.is_some() {
            // Over his head and dropping in behind him: he goes back for
            // it, to where it comes down within his reach.
            let gx = self.own_goal_x(team);
            let back = self.path.iter().find(|p| p.t >= now && (p.x - kx) * (from_x - kx) <= 0.0 && (p.x - gx) * (kx - gx) >= 0.0 && p.z <= top);
            if let Some(p) = back {
                (t, y, kx, z) = (p.t - now, p.y, p.x, p.z);
            }
        } else if !penalty && ((y - mid).abs() > GOAL_WIDTH / 2.0 + 1.2 || z > 3.2) {
            // Going wide: he watches it.
            return;
        }
        let reflexes = self.attr(k, |a| a.reflexes);
        let posn = self.attr(k, |a| a.gk_positioning);
        let mut ty = y + self.rng.normal(0.0, f64::from((0.25 * (1.0 - posn)).max(0.01))) as f32;
        let mut react = (0.11 + 0.2 * (1.0 - reflexes)).max(0.05);
        if penalty {
            // He has to guess before the ball is struck, and now and then
            // he stands his ground. He goes as it is struck: the push-off
            // takes a moment.
            react = 0.1;
            let reads = 0.33 + 0.16 * (0.5 * reflexes + 0.5 * posn) * (0.9 + 0.1 * self.sheets[team].drill.set_pieces);
            let side = if y >= mid { 1.0 } else { -1.0 };
            let side = if self.rng.chance(f64::from(reads)) { side } else { -side };
            ty = if self.rng.chance(0.06) { mid } else { mid + side * 2.6 };
        } else {
            // Bodies in the way hide the ball.
            let bp = self.ball_pos();
            let kp = self.pos(k);
            let unsighted = (0..self.agents.len().min(22))
                .filter(|&i| i != k && self.agents[i].on_pitch && i != self.kick.kicker)
                .filter(|&i| {
                    let (lane, tt) = segment_distance(self.pos(i), bp, kp);
                    lane < 0.8 && tt > 0.1 && tt < 0.9
                })
                .count()
                .min(2) as f32;
            react += 0.06 * unsighted;
        }
        let delta = ty - self.agents[k].y;
        let momentum = (self.agents[k].vy * delta.signum()).clamp(-4., 4.);
        react = (react - 0.024 * momentum).max(0.07).max(self.agents[k].recover_at - self.clock);
        let style = if !penalty && t < 0.34 && z < 1.15 {
            Save::Spread
        } else if z > 1.72 {
            Save::High
        } else if delta.abs() < 0.38 {
            Save::Set
        } else if delta.abs() < 1. && t - react > 0.32 {
            Save::Step
        } else if z < 0.67 {
            Save::Collapse
        } else {
            Save::Extension
        };
        if self.record {
            let mut m = Move::new(self.step / FRAME_EVERY, k, MoveKind::KeeperSet);
            m.save = Some(style);
            m.early_ms = self.flight_ms;
            m.direction = Some(bearing(kx - self.agents[k].x, delta));
            self.moves.push(m);
        }
        // How far across he gets: a dive covers so much, and a shot from
        // further out gives him time for a step or two first.
        let agile = self.move_attr(k, |a| a.agility);
        let speed = DIVE_SPEED() * (0.8 + 0.4 * agile);
        let travel = DIVE_TRAVEL() * (0.85 + 0.3 * agile);
        let travel = (travel + KEEPER_STEP() * (t - react - travel / speed).max(0.) + momentum * 0.052).max(0.);
        self.agents[k].save_style = style;
        let a = &mut self.agents[k];
        a.dive = Some((kx, a.y + (ty - a.y).clamp(-travel, travel)));
        a.dive_at = self.clock + react;
        a.dive_until = self.clock + t + 0.3;
        self.spend_action_energy(k, 1.2);
    }

    // ----- kicks -----------------------------------------------------------------------

    /// Sends the ball on its way.
    fn launch(&mut self, kicker: usize, vel: (f32, f32, f32), kind: KickKind, to: Option<usize>, target: (f32, f32)) {
        if self.ball == Ball::Held(kicker) && self.carry.hands && !self.throw {
            self.bz = 0.;
        }
        self.mark_kick(kicker, vel, kind);
        self.strike_left = None;
        self.bspin = if vel.2 > 2. && !self.throw { physics::Spin::kick(vel.0, vel.1, 0., -12., false) } else { Default::default() };
        self.stamp_rotation();
        // A keeper's call to come for a cross is for that ball only: once
        // anyone else plays it, he judges the next one afresh.
        self.claim = None;
        let team = self.agents[kicker].team;
        let (mut offside, mut tight, mut held) = (0u32, 0u32, 0u32);
        let mut line_x = self.length() / 2.0;
        if !self.no_offside && !self.throw {
            let line = self.offside_line(team);
            let bf = self.to_frac(team, self.bx);
            let at = line.max(bf);
            line_x = if team == 0 { at * self.length() } else { (1.0 - at) * self.length() };
            let var = self.cond.referee.var > 0;
            // The assistant judges by eye: the closer the call, the likelier
            // he gets it wrong, and a runner going forward looks further
            // ahead than he is (the flash-lag effect), so most errors flag
            // a player who was onside.
            let sd = 0.2 + 0.45 * (1.0 - f32::from(self.cond.referee.accuracy) / 100.0);
            let dir = if team == 0 { 1.0 } else { -1.0 };
            for j in self.on_pitch(team) {
                if j == kicker || j >= 32 {
                    continue;
                }
                let f = self.to_frac(team, self.agents[j].x);
                let margin = (f - at) * self.length();
                if f <= 0.5 || margin < -2.0 {
                    continue;
                }
                let lag = 0.05 * (self.agents[j].vx * dir).clamp(0.0, 6.0);
                let seen = margin + lag + self.rng.normal(0.0, f64::from(sd)) as f32;
                let truly = margin > 0.0;
                // With VAR the assistant keeps his flag down on a tight call
                // and lets the review settle it.
                let flag_at = if var { 0.6 } else { 0.0 };
                if seen > flag_at {
                    offside |= 1 << j;
                } else if truly {
                    tight |= 1 << j;
                    self.tight_margin[j] = margin;
                    if seen > 0.0 {
                        held |= 1 << j;
                    }
                }
            }
        }
        let from_throw = self.throw;
        let headed = std::mem::take(&mut self.headed_kick);
        let from_dead = self.dead_ball;
        self.no_offside = false;
        self.throw = false;
        self.dead_ball = false;
        self.restart_taker = if from_dead { Some(kicker) } else { None };
        self.guard = None;
        self.ball = Ball::Free;
        self.bvx = vel.0;
        self.bvy = vel.1;
        self.bvz = vel.2;
        if self.bz < 0.05 && vel.2 > 0.0 {
            self.bz = 0.05;
        }
        let air = if self.bz > 1.0 {
            2
        } else if vel.2 > 1.5 {
            1
        } else {
            0
        };
        if TRACE.load(std::sync::atomic::Ordering::Relaxed) {
            eprintln!(
                "  {:.1} KICK {:?} by {} t{} {:?} from ({:.0},{:.0}) to {:?} ({:.0},{:.0}) air={} v={:.0}",
                self.clock,
                kind,
                kicker,
                team,
                self.agents[kicker].slot.position,
                self.bx,
                self.by,
                to,
                target.0,
                target.1,
                air,
                (vel.0 * vel.0 + vel.1 * vel.1).sqrt()
            );
        }
        self.kick = Kick { kind, kicker, team, from: (self.bx, self.by), at: self.clock, to, target, offside, tight, held, settled: false, air, line_x, step: self.step, from_throw, headed };
        self.last_touch = kicker;
        self.dribble_target = None;
        self.agents[kicker].busy = 0.25;
        self.refresh_path();
        let now = self.clock;
        for j in 0..self.agents.len() {
            let delay = if Some(j) == to {
                0.05
            } else if self.agents[j].team == team {
                0.25
            } else {
                // A man marking the receiver watches him, not the ball: a good
                // marker is on a pass to his man sooner.
                let watching = to.is_some() && self.marking.get(j).copied().flatten() == to;
                let marker = if watching { 1.0 - 0.9 * (self.attr(j, |a| a.marking) - 0.7) } else { 1.0 };
                self.react_delay(j) * self.organised(self.agents[j].team, j, target) * marker
            };
            self.agents[j].react_at = now + delay;
        }
        self.chasers.clear();
        self.plan_now = true;
    }

    /// Where to aim a pass: where the teammate will be when it gets there,
    /// and ahead of him only when he is running forward. A player standing
    /// still, or coming short, gets it to feet; nobody is led towards the
    /// goal he is running away from.
    pub(super) fn lead_point(&self, m: usize) -> (f32, f32) {
        let team = self.agents[m].team;
        let dir = if team == 0 { 1.0 } else { -1.0 };
        let base = match self.agents[m].slot.position {
            ST | LW | RW | AM => 3.0,
            _ => 1.0,
        };
        let a = &self.agents[m];
        let forward = a.vx * dir;
        // How much of a forward run there is to lead: none when he is
        // standing or checking back, all of it at a jog and quicker.
        let running = ((forward - 1.0) / 3.0).clamp(0.0, 1.0);
        // `stride`: how much of his run he is played into when he is only
        // jogging. A man at full tilt is always played into his stride.
        let (lead, stride, flat_out) = match self.instr(team).reception {
            Reception::Balanced => (base * running, 0.5, 1.0),
            Reception::Feet => (base * 0.3 * running, 0.0, 0.7),
            Reception::Space => {
                // Into the path of the runner: further ahead, but a ball in
                // behind the back line is for the runner's pace to win, not
                // a free run on goal.
                let ahead = self.to_frac(team, a.x) * self.length() + base;
                let line = self.offside_line(team) * self.length();
                ((base + (base * 0.5 + 0.5).min((line - ahead).max(0.0))) * running.max(0.35), 1.0, 1.0)
            }
        };
        // Where he will be when it gets there. One standing or jogging pulls
        // up as it is played and takes it to feet; the faster he is going,
        // the more of his run the ball has to be played into.
        let to_gk = a.slot.position == GK;
        let t = self.pass_time(team, self.ball_pos(), (a.x, a.y), to_gk).min(2.5);
        let s = a.vx.hypot(a.vy);
        let on = ((s - 2.0) / 3.0).clamp(0.0, 1.0);
        let keep = stride + (flat_out - stride) * on;
        let go = s * t;
        let stop = (s * s / 14.0).min(go);
        let ahead = stop + (go - stop) * keep;
        let (ux, uy) = if s > 0.1 { (a.vx / s, a.vy / s) } else { (0.0, 0.0) };
        let x = a.x + ux * ahead + dir * lead;
        let y = a.y + uy * ahead;
        // Touchline awareness: pros lead wide runners inside the pitch rather than
        // onto the white paint, keeping a 2.6m inward buffer for balls into space.
        let (l, w) = (self.length(), self.width());
        let margin_y = if s > 1.2 || lead.abs() > 0.5 { 2.6 } else { 1.4 };
        let margin_x = if s > 1.2 || lead.abs() > 0.5 { 2.0 } else { 1.2 };
        let mut aim = (x.clamp(margin_x, l - margin_x), y.clamp(margin_y, w - margin_y));
        // Weighted for the runner: a ball into space is a race, and a passer
        // who sees a defender winning it plays it shorter, into the runner's
        // path before the defender gets there, rather than to the spot the
        // runner would reach in his own time.
        let here = (a.x, a.y);
        if dist(aim, here) > RACE_LEAD() && self.race_margin(m, self.ball_pos(), aim) < RACE_MARGIN() {
            for f in [0.75f32, 0.5, 0.25] {
                let pt = (here.0 + (aim.0 - here.0) * f, here.1 + (aim.1 - here.1) * f);
                if self.race_margin(m, self.ball_pos(), pt) >= RACE_MARGIN() {
                    aim = pt;
                    break;
                }
            }
        }
        aim
    }

    /// Seconds by which `m` gets to a ball played from `from` to `pt` before
    /// the quickest opponent does (negative when an opponent gets there
    /// first): the ball's flight, the receiver's run, and each opponent's
    /// run once he has read it.
    pub(super) fn race_margin(&self, m: usize, from: (f32, f32), pt: (f32, f32)) -> f32 {
        let team = self.agents[m].team;
        let to_gk = self.agents[m].slot.position == GK;
        let t_ball = self.pass_time(team, from, pt, to_gk);
        let t_m = self.reach_time(m, pt, 0.7).max(t_ball);
        let mut t_o = f32::INFINITY;
        for o in self.on_pitch(1 - team) {
            if dist(self.pos(o), pt) > 30.0 {
                continue;
            }
            let react = (0.2 + 0.4 * (1.0 - self.anticipation(o))).max(0.06);
            t_o = t_o.min(self.reach_time(o, pt, 0.9) + react);
        }
        t_o - t_m
    }

    /// What becomes of a ball in the air from `from` to `target` for `m`, as
    /// the passer reads it (`miss`: his own error with it). It is a matter
    /// of time: who can meet the ball first on its way down, or after it has
    /// bounced and run on, and how long the receiver has with it before a
    /// defender, the keeper or the line. A man met by a defender under a
    /// dropping ball rarely comes away with it.
    pub(super) fn air_ball(&self, m: usize, from: (f32, f32), target: (f32, f32), miss: f32) -> AirBall {
        let team = self.agents[m].team;
        let d = dist(from, target).max(0.1);
        let path = &self.lofts[(d.round() as usize).min(LOFT_MAX)];
        let (ux, uy) = ((target.0 - from.0) / d, (target.1 - from.1) / d);
        let (l, w) = (self.length(), self.width());
        let at = |q: &physics::PathPoint| (from.0 + ux * q.x, from.1 + uy * q.x);
        let out = path.iter().find(|q| {
            let (x, y) = at(q);
            !(0.0..=l).contains(&x) || !(0.0..=w).contains(&y)
        });
        let out = out.map_or(f32::INFINITY, |q| q.t);
        // When `i` first gets to it, looking no further than `until`. A man
        // who never does chases it to where it was last in play.
        let meet = |i: usize, lag: f32, until: f32| {
            let high = self.head_reach(i);
            let (a, legs) = (&self.agents[i], self.legs(i));
            // Nobody is there sooner than flat out all the way, so only the
            // spots that leaves open are worth working out in full.
            let flat = legs.0.max(a.vx.hypot(a.vy)) * 1.001;
            let need = |to| self.reach_time_on(i, legs, to, 0.7) + lag;
            let mut last = None;
            for q in path.iter().take_while(|q| q.t < out && q.t <= until).filter(|q| q.z <= high) {
                let to = at(q);
                let far = 0.7 + flat * (q.t - lag).max(0.0) + 0.01;
                let (dx, dy) = (to.0 - a.x, to.1 - a.y);
                if dx * dx + dy * dy <= far * far && need(to) <= q.t {
                    return q.t;
                }
                last = Some(to);
            }
            last.map_or(f32::INFINITY, need)
        };
        let mine = meet(m, 0.2, f32::INFINITY);
        if !mine.is_finite() {
            return AirBall { clean: 0.0, second: 0.0, rival: None };
        }
        // Someone further behind him than this is no danger.
        let far = mine + 2.0;
        let (mut man, mut keeper, mut rival) = (f32::INFINITY, f32::INFINITY, None);
        for o in self.on_pitch(1 - team) {
            let t = meet(o, (0.2 + 0.4 * (1.0 - self.anticipation(o))).max(0.06), far);
            if self.agents[o].slot.position == GK {
                keeper = keeper.min(t);
            } else if t < man {
                (man, rival) = (t, Some(o));
            }
        }
        // Another man, or the line, spoils it most when he is there with him,
        // and less the longer he has with it first.
        let spoils = |share: f32, other: f32, time: f32| 1.0 - share * (-(other - mine).max(0.0) / time.max(0.01)).exp();
        let clean = AIR_CLEAN()
            * (1.0 - 0.3 * miss.clamp(0.0, 0.8))
            * spoils(AIR_DUEL(), man, AIR_DUEL_TIME())
            * spoils(AIR_KEEPER(), keeper, AIR_KEEPER_TIME())
            * spoils(AIR_OUT(), out, AIR_OUT_TIME());
        let second = SECOND_BALL() * spoils(1.0, out, SECOND_OUT_TIME()) * spoils(SECOND_KEEPER(), keeper, SECOND_KEEPER_TIME());
        AirBall { clean: clamp01(clean), second, rival }
    }

    /// Works out how balls in the air of every length travel on this pitch,
    /// once for the match.
    pub(super) fn plan_lofts(&mut self) {
        let friction = self.friction();
        self.lofts = (0..=LOFT_MAX)
            .map(|d| {
                let d = (d as f32).max(4.0);
                let elev = loft_elevation(d);
                let v = physics::loft_speed(d, elev);
                let ball = BallBody { z: 0.05, vx: v * elev.cos(), vz: v * elev.sin(), ..BallBody::default() };
                // On its way up it is over everybody's head.
                let path = ball.path(friction, 6.0, 0.1);
                let top = path.windows(2).position(|q| q[1].z < q[0].z).unwrap_or(0);
                path[top..].to_vec()
            })
            .collect();
    }

    // Execution, interception and the receiving player's time budget
    // must agree on which passes travel on the ground. Only a long pass
    // back to the keeper stays down unless it has to clear a man; other
    // deliveries beyond 28 m are lofted like any long ball.
    pub(super) fn pass_lofted(&self, team: usize, from: (f32, f32), target: (f32, f32), to_gk: bool) -> bool {
        let d = dist(from, target);
        let back_to_gk = to_gk && (from.0 - target.0) * (if team == 0 { 1. } else { -1. }) > 0.5 * d;
        self.throw || (d > 28. && !back_to_gk) || (d > 14. && self.on_pitch(1 - team).into_iter().any(|o| {
            let (lane, t) = segment_distance(self.pos(o), from, target);
            lane < 1.1 && t > 0.1 && t < 0.8
        }))
    }

    pub(super) fn pass_time(&self, team: usize, from: (f32, f32), target: (f32, f32), to_gk: bool) -> f32 {
        let d = dist(from, target);
        if self.pass_lofted(team, from, target, to_gk) { d / PASS_PACE().max(f32::EPSILON) } else { self.ground_time(team, d) }
    }

    /// Roughly how long a pass along the ground of `d` metres from `team`
    /// takes to get there.
    pub(super) fn ground_time(&self, team: usize, d: f32) -> f32 {
        self.ground_time_to(team, d, d)
    }

    /// Roughly how long a pass along the ground of `d` metres from `team`
    /// takes to cover its first `x` metres: it leaves the boot quicker than
    /// it arrives, so most of its time is spent on the far end of its way.
    pub(super) fn ground_time_to(&self, team: usize, d: f32, x: f32) -> f32 {
        let tempo = f32::from(self.instr(team).tempo) / 100.0;
        let arrive = 6.5 + 3.5 * tempo + if d > 18.0 { 1.5 } else { 0.0 };
        let slow = 1.2 * self.friction();
        let v0 = (arrive * arrive + 2.0 * slow * d).sqrt();
        let x = x.clamp(0.0, d);
        (v0 - (v0 * v0 - 2.0 * slow * x).max(0.0).sqrt()) / slow.max(0.01)
    }

    /// A ball from a team-mate is arriving: he can play it on first time
    /// or control it. It is the same choice as any other on the ball
    /// (`decide`), made now: a pass first time has to meet the ball as it
    /// comes, so it goes astray as often as his touch would fail to kill
    /// that ball (`touch_risk`), and controlling it costs the look he needs
    /// before he can play (`look_time`), while the men around him close in.
    /// He plays it first time when that beats both keeping it and the same
    /// pass a moment later. No roll decides it.
    fn first_time_look(&mut self, i: usize, b: &BallBody, d: f32) -> bool {
        if b.vx.hypot(b.vy) > 24.0 {
            return false;
        }
        let team = self.agents[i].team;
        let (miss, loose) = self.touch_risk(i, b, d);
        let flight = if !self.kick.settled && self.kick.team == team { (self.clock - self.kick.at).max(0.0) } else { 0.0 };
        let tempo = f32::from(self.instr(team).tempo) / 100.0;
        // The look he would take once it is under control (`give_ball`),
        // cut short by a man coming at him (`carrier_step`).
        let mut wait = (self.look_time(i, flight) * (0.6 + 0.8 * (1.0 - tempo))).max(LOOK_MIN());
        let arrive = self.arrival(i);
        if arrive < wait {
            let cool = (HURRY_USE() + HURRY_COOL() * (self.attr(i, |a| a.composure) - 0.7)).clamp(0.2, 1.0);
            wait = wait.min((arrive * cool).max(HURRY_MIN()));
        }
        self.first_look = Some(FirstLook { miss: miss.clamp(0.0, 0.65), loose, wait });
        self.first_look_played = false;
        self.decide(i);
        self.first_look = None;
        std::mem::take(&mut self.first_look_played)
    }

    /// The chance each pass arrives if `c` plays it `wait` seconds from
    /// now, with the opponents where they are heading: the man who gets to
    /// him first closes him down as `arrival` reads it, the rest go on the
    /// way they are going.
    pub(super) fn pass_odds_after(&mut self, c: usize, wait: f32) -> Vec<f32> {
        let team = self.agents[c].team;
        let (l, w) = (self.length(), self.width());
        let cp = self.pos(c);
        let opps = self.on_pitch(1 - team);
        let saved: Vec<(usize, f32, f32)> = opps.iter().map(|&o| (o, self.agents[o].x, self.agents[o].y)).collect();
        // The presser: soonest to him, at the closing pace `arrival` uses.
        let presser = opps
            .iter()
            .filter(|&&o| self.agents[o].beaten_timer <= 0.0)
            .map(|&o| {
                let b = &self.agents[o];
                let (dx, dy) = (cp.0 - b.x, cp.1 - b.y);
                let d = dx.hypot(dy).max(0.1);
                let closing = (((b.vx - self.agents[c].vx) * dx + (b.vy - self.agents[c].vy) * dy) / d).max(HURRY_SETOFF());
                ((d - HURRY_REACH()).max(0.0) / closing + b.busy.max(0.0), o, closing)
            })
            .min_by(|a, b| a.0.total_cmp(&b.0));
        for &o in &opps {
            let a = &mut self.agents[o];
            match presser {
                Some((_, p, closing)) if p == o => {
                    let (dx, dy) = (cp.0 - a.x, cp.1 - a.y);
                    let d = dx.hypot(dy).max(0.1);
                    let step = (closing * (wait - a.busy.max(0.0)).max(0.0)).min((d - HURRY_REACH()).max(0.0));
                    a.x += dx / d * step;
                    a.y += dy / d * step;
                }
                _ => {
                    a.x = (a.x + a.vx * wait).clamp(0.0, l);
                    a.y = (a.y + a.vy * wait).clamp(0.0, w);
                }
            }
        }
        let odds = (0..self.agents.len())
            .map(|m| if m == c || !self.agents[m].on_pitch || self.agents[m].team != team { 0.0 } else { self.pass_success(c, m, self.lead_point(m)).0 })
            .collect();
        for (o, x, y) in saved {
            self.agents[o].x = x;
            self.agents[o].y = y;
        }
        odds
    }

    pub(super) fn pass(&mut self, c: usize, m: usize) {
        let first_time = std::mem::take(&mut self.first_time_pass);
        let team = self.agents[c].team;
        let from = self.ball_pos();
        let target = self.lead_point(m);
        let d = dist(from, target).max(1.0);
        self.stats[team].passes += 1;
        self.note_pass(c, m, target);
        let gk = self.agents[c].slot.position == GK;
        // A keeper with the ball in his hands throws a ball he can reach.
        let thrown = gk && self.carry.hands && d <= 40.0;
        let skill = if thrown {
            self.attr_or(c, |a| a.throwing, |a| a.kicking)
        } else if gk {
            self.attr(c, |a| a.kicking)
        } else {
            0.75 * self.attr(c, |a| a.passing) + 0.25 * self.attr_or(c, |a| a.technique, |a| a.passing)
        };
        let long = d > 30.0;
        let pr = self.pressure(c, 2.5).min(2.0);
        // ---- U5 Signature Passing Moves ----
        let (cid, mid) = (self.agents[c].player.id, self.agents[m].player.id);
        let can_flavour = self.clock - self.last_flavour_note >= 4.0;
        // 1. One-Two (give-and-go) or Third-Man Run completion.
        let mut fired_move = false;
        if let Some((orig, recv, exp)) = self.one_two {
            if c == recv && self.clock <= exp && self.agents[orig].on_pitch && self.agents[orig].team == team {
                let oid = self.agents[orig].player.id;
                if m == orig && self.to_frac(team, self.agents[m].x) > self.to_frac(team, from.0) + 0.02 {
                    self.push_note(team, NoteKind::OneTwo { passer: oid, partner: cid });
                    self.last_flavour_note = self.clock;
                    fired_move = true;
                } else if m != orig && self.to_frac(team, self.agents[m].x) > self.to_frac(team, from.0) + 0.06 && can_flavour && self.rng.chance(0.45) {
                    self.push_note(team, NoteKind::ThirdManRun { passer: oid, layoff: cid, runner: mid });
                    self.last_flavour_note = self.clock;
                    fired_move = true;
                }
            }
            self.one_two = None;
        }
        // Start a potential one-two / third-man sequence on a crisp short pass in the attacking half.
        if !gk && !fired_move && d >= 4.0 && d <= 15.0 && self.to_frac(team, from.0) >= 0.45 {
            let vision = self.attr(c, |a| a.vision);
            let teamwork = self.attr(c, |a| a.teamwork);
            if vision + teamwork >= 1.25 {
                self.one_two = Some((c, m, self.clock + 2.8));
            }
        }
        // 2. Quick counter-attack distribution by the goalkeeper.
        if gk && d >= 32.0 && self.clock - self.won_at[team] <= 3.5 && self.to_frac(team, target.0) >= 0.45 && self.rng.chance(0.45) {
            self.push_note(team, NoteKind::QuickCounterDist { keeper: cid, target: mid });
            self.last_flavour_note = self.clock;
            fired_move = true;
        }
        // 3. Cut-back from the byline into the penalty-spot danger zone.
        if !gk && !fired_move && self.to_frac(team, from.0) >= 0.87 && (from.1 - self.width() / 2.0).abs() >= 9.0 && (target.1 - self.width() / 2.0).abs() <= 11.5 && self.to_frac(team, target.0) < self.to_frac(team, from.0) - 0.025 {
            self.push_note(team, NoteKind::CutBack { passer: cid, target: mid });
            self.last_flavour_note = self.clock;
            fired_move = true;
        }
        // 4. Switch of play (Hollywood diagonal 38m+).
        if !gk && !fired_move && can_flavour && d >= 38.0 && (from.1 - target.1).abs() >= 28.0 && skill >= 0.65 && self.rng.chance(0.42) {
            self.push_note(team, NoteKind::SwitchOfPlay { passer: cid, target: mid });
            self.last_flavour_note = self.clock;
            fired_move = true;
        }
        let mut special_contact = None;
        // 5. Flair passes in the attacking third: Backheel, Trivela, Dummy/Step-over leave.
        if !gk && !fired_move && can_flavour && self.to_frac(team, from.0) >= 0.62 {
            let flair = self.attr(c, |a| a.flair);
            let tech = self.attr_or(c, |a| a.technique, |a| a.passing);
            if flair >= 0.72 && tech >= 0.68 {
                if d <= 9.5 && self.rng.chance(0.06) {
                    special_contact = Some(Surface::Heel);
                    self.push_note(team, NoteKind::Backheel { passer: cid, target: mid });
                    self.last_flavour_note = self.clock;
                } else if (14.0..=34.0).contains(&d) && (from.1 - self.width() / 2.0).abs() >= 10.0 && self.rng.chance(0.07) {
                    special_contact = Some(Surface::Outside);
                    self.push_note(team, NoteKind::Trivela { passer: cid, target: mid });
                    self.last_flavour_note = self.clock;
                } else if d >= 10.0 && d <= 26.0 && self.rng.chance(0.05) {
                    if let Some(dummier) = self.on_pitch(team).into_iter().find(|&j| {
                        j != c && j != m && {
                            let (lane, t) = segment_distance(self.pos(j), from, target);
                            lane < 2.2 && t > 0.25 && t < 0.75
                        }
                    }) {
                        let did = self.agents[dummier].player.id;
                        self.push_note(team, NoteKind::DummyLeave { dummy: did, receiver: mid });
                        self.last_flavour_note = self.clock;
                    }
                }
            }
        }
        // 6. Track risky short passes into heavy pressure for Hospital Pass detection.
        if !gk && d <= 16.0 && self.pressure(m, 2.8) >= 0.75 && (pr >= 0.55 || self.attr(c, |a| a.composure) < 0.58) {
            self.last_hospital = Some((c, m, self.clock + 1.8));
        }
        let foot = self.strike_foot(c);
        let mut sigma = (PASS_ERROR() + 0.085 * (1.0 - skill)).max(PASS_ERROR() * 0.35) * (1.0 + 0.5 * pr) * foot;
        // Simple short passes under low pressure are far crisper than 25m balls.
        if d < 14.0 && pr < 0.35 {
            let short_scale = (d / 14.0).clamp(0.32, 1.0);
            sigma *= short_scale;
        }
        sigma += 0.25 * self.weather_pass_penalty(long);
        if long {
            sigma *= 1.2;
        }
        // A ball into space has to be weighted for the runner to reach it.
        if self.instr(team).reception == Reception::Space {
            sigma *= 1.1;
        }
        // A side not yet drilled in its build-up loses more balls at the back.
        let drill = self.sheets[team].drill.build_up;
        if drill < 1.0 && self.to_frac(team, from.0) < 0.35 {
            sigma *= 1.0 + 0.6 * (1.0 - drill);
        }
        let lofted = self.pass_lofted(team, from, target, self.agents[m].slot.position == GK);
        let base_ang = (target.1 - from.1).atan2(target.0 - from.0);
        // The error is his: he can't see it coming and steer it back in,
        // so a ball to a man on the touchline that drifts wide goes out.
        let mut err = self.rng.normal(0.0, f64::from(sigma)) as f32;
        // Now and then a ball along the ground comes off his foot wrong:
        // off line and badly weighted. A poorer passer, a longer ball and a
        // man on him make it likelier, as he weighed when he chose it. A
        // ball in the air carries its own error in length and line below.
        let scuff = !lofted && self.rng.chance(f64::from(self.pass_miss(c, d, false).clamp(0.0, 0.8)));
        // Played first time, the ball he could not have killed he does not
        // steer cleanly either: the odds he weighed (`first_time_look`).
        let scuff = scuff || (first_time && self.rng.chance(f64::from(self.first_look.map_or(0.0, |f| f.miss))));
        let weight = if scuff {
            // How badly depends on what made it hard: the length, and a man
            // on him, a 30 m ball going as wrong as any. Hit first time it can
            // go anywhere.
            let hard = if first_time { 1.0 } else { (((d / 60.0).powf(1.6) + SCUFF_PRESSURE() * self.pressure(c, 2.5)) / (0.5f32).powf(1.6)).min(1.0) };
            let size = SCUFF_EASY() + (1.0 - SCUFF_EASY()) * hard;
            let off = self.rng.uniform(0.25, 0.6) as f32 * size;
            err += if self.rng.chance(0.5) { off } else { -off };
            1.0 + (self.rng.uniform(0.5, 1.5) as f32 - 1.0) * size
        } else {
            1.0
        };
        let ang = base_ang + err;
        let vel = if lofted {
            let elev = if self.throw { 0.42 } else { loft_elevation(d) };
            let dd = d * (1.0 + self.rng.normal(0.0, f64::from((0.04 + 0.1 * (1.0 - skill)).max(0.01))) as f32);
            let v = physics::loft_speed(dd.max(4.0), elev);
            (v * elev.cos() * ang.cos(), v * elev.cos() * ang.sin(), v * elev.sin())
        } else {
            let tempo = f32::from(self.instr(team).tempo) / 100.0;
            let arrive = 6.5 + 3.5 * tempo + if d > 18.0 { 1.5 } else { 0.0 };
            let speed_sd = if d < 12.0 && pr < 0.3 {
                (0.014 + 0.028 * (1.0 - skill)).max(0.005)
            } else {
                (0.03 + 0.06 * (1.0 - skill)).max(0.008)
            };
            let v = physics::ground_speed(d, arrive, self.friction()) * weight * (1.0 + self.rng.normal(0.0, f64::from(speed_sd)) as f32);
            (v * ang.cos(), v * ang.sin(), 0.0)
        };
        self.launch(c, vel, KickKind::Pass, Some(m), target);
        if self.record && special_contact.is_some() {
            if let Some(kick) = self.moves.last_mut().filter(|m| m.kind == MoveKind::Pass) {
                kick.surface = special_contact;
            }
        }
    }

    /// Gets rid of the ball. A keeper (and a long defensive throw) aims long
    /// at a teammate, and that is a pass like any other. An outfielder in
    /// trouble clears: high and far up the pitch, away from the middle and
    /// towards a forward's channel when there is one, out for a throw when
    /// he is hemmed in by the touchline. A clearance is not a pass, so it
    /// is never booked as a misplaced one.
    pub(super) fn clear(&mut self, c: usize) {
        let team = self.agents[c].team;
        let p = self.pos(c);
        let gk = self.agents[c].slot.position == GK;
        if gk && !self.in_box(team, p) {
            let kid = self.agents[c].player.id;
            self.push_note(team, NoteKind::SweeperClearance { keeper: kid });
        }
        if gk || self.throw {
            // Long to the furthest forward teammate, or for a keeper, the
            // furthest forward one its distribution aims at.
            let aimed = gk && self.instr(team).gk_target != GkTarget::Any;
            let weight = |m: usize| {
                let f = self.to_frac(team, self.agents[m].x);
                if aimed && self.keeper_target(team, m, f - 0.1) > 1.0 {
                    f + 1.0
                } else {
                    f
                }
            };
            let reach = if self.throw { 30.0 } else { 75.0 };
            let target_mate = self
                .on_pitch(team)
                .into_iter()
                .filter(|&m| m != c && dist(p, self.pos(m)) > 12.0 && dist(p, self.pos(m)) < reach)
                .max_by(|&a, &b| weight(a).total_cmp(&weight(b)));
            if let Some(m) = target_mate {
                self.pass(c, m);
                return;
            }
        }
        self.record_action(c, ActionKind::Clearance);
        let dir = if team == 0 { 1.0 } else { -1.0 };
        let (l, w) = (self.length(), self.width());
        let power = 0.5 * self.phys_attr(c, |a| a.strength) + 0.5 * self.attr_or(c, |a| a.technique, |a| a.passing);
        let clean = 0.6 * self.attr(c, |a| a.passing) + 0.4 * self.attr(c, |a| a.composure);
        let pressure = self.pressure(c, 2.5).min(2.0);
        // Hemmed in by the touchline in his own half: put it out for a throw.
        let near_line = p.1 < 4.0 || p.1 > w - 4.0;
        // Hemmed in by his own byline, wide of the goal: behind for a corner
        // rather than across the face of his goal.
        let byline = self.to_frac(team, p.0) * l < 5.0 && (p.1 - w / 2.0).abs() > 10.0;
        let to = if near_line && pressure > 0.4 && self.to_frac(team, p.0) < 0.45 {
            let out = if p.1 < w / 2.0 { -3.0 } else { w + 3.0 };
            (p.0 + dir * self.rng.uniform(6.0, 18.0) as f32, out)
        } else if byline && pressure > 0.4 {
            let wide = if p.1 < w / 2.0 { -1.0 } else { 1.0 };
            (self.own_goal_x(team) - dir * 3.0, p.1 + wide * self.rng.uniform(1.0, 6.0) as f32)
        } else {
            let d = (32.0 + 18.0 * power + self.rng.normal(0.0, 5.0) as f32) * if self.throw { 0.5 } else { 1.0 };
            // Towards the flank the ball is on, or a forward's channel.
            let side = if p.1 < w / 2.0 { -1.0 } else { 1.0 };
            let channel = self
                .on_pitch(team)
                .into_iter()
                .filter(|&m| m != c && matches!(self.agents[m].slot.position, ST | LW | RW | AM))
                .map(|m| self.pos(m))
                .filter(|mp| (mp.0 - p.0) * dir > 20.0)
                .min_by(|a, b| (a.1 - p.1).abs().total_cmp(&(b.1 - p.1).abs()));
            let aim_y = match channel {
                Some(mp) => mp.1 + self.rng.normal(0.0, 6.0) as f32,
                None => w / 2.0 + side * w * 0.3 + self.rng.normal(0.0, 8.0) as f32,
            };
            let spray = (1.0 - clean).max(0.0) * 10.0 + 4.0 * pressure;
            let mut x = p.0 + dir * d;
            let mut y = aim_y + self.rng.normal(0.0, f64::from(spray)) as f32;
            // Far upfield it goes into the corner for the forwards to
            // chase, not at the goal.
            let near_line = self.attack_goal_x(team) - dir * 6.0;
            if self.to_frac(team, p.0) > 0.5 && (x - near_line) * dir > 0.0 {
                x = self.attack_goal_x(team) - dir * self.rng.uniform(3.0, 10.0) as f32;
                if (y - w / 2.0).abs() < 14.0 {
                    let side = if p.1 < w / 2.0 { -1.0 } else { 1.0 };
                    y = w / 2.0 + side * self.rng.uniform(14.0, 28.0) as f32;
                }
            }
            (x.clamp(-2.0, l + 2.0), y.clamp(-3.0, w + 3.0))
        };
        let d = dist(p, to).max(5.0);
        let ang = (to.1 - p.1).atan2(to.0 - p.0);
        let elev = (0.62 + self.rng.uniform(-0.08, 0.12) as f32).min(0.8);
        let v = physics::loft_speed(d, elev);
        self.spend_action_energy(c, 0.5);
        self.launch(c, (v * elev.cos() * ang.cos(), v * elev.cos() * ang.sin(), v * elev.sin()), KickKind::Clear, None, to);
    }

    /// An open-play cross, aimed where the crosser's instructions say.
    pub(super) fn cross(&mut self, c: usize) {
        let team = self.agents[c].team;
        let p = self.pos(c);
        self.an.teams[team].crosses += 1;
        self.crossed_at[team] = self.clock;
        let aim = match self.beh(c).cross_target {
            CrossTarget::Any => match self.instr(team).advanced.post_focus {
                PostFocus::Any => self.delivery_point(team, Delivery::Mixed, p.1),
                PostFocus::NearPost => self.delivery_point(team, Delivery::NearPost, p.1),
                PostFocus::FarPost => self.delivery_point(team, Delivery::FarPost, p.1),
            },
            CrossTarget::NearPost => self.delivery_point(team, Delivery::NearPost, p.1),
            CrossTarget::Centre => self.delivery_point(team, Delivery::Centre, p.1),
            CrossTarget::FarPost => self.delivery_point(team, Delivery::FarPost, p.1),
            CrossTarget::TargetForward => {
                let goal = self.goal_centre(team);
                let big = self.on_pitch(team).into_iter().filter(|&i| i != c && dist(self.pos(i), goal) < 22.0 && self.agents[i].slot.position != GK).max_by(
                    |&a, &b| {
                        let wa = self.aerial(a) * if self.beh(a).hold_up { 1.3 } else { 1.0 };
                        let wb = self.aerial(b) * if self.beh(b).hold_up { 1.3 } else { 1.0 };
                        wa.total_cmp(&wb)
                    },
                );
                match big {
                    Some(m) => self.pos(m),
                    None => self.delivery_point(team, Delivery::Centre, p.1),
                }
            }
        };
        let aim = if self.beh(c).cross_target == CrossTarget::TargetForward { aim } else { self.cross_pick(c, aim) };
        let foot = self.strike_foot(c);
        let accuracy = 1.0 - (1.0 - self.cross_accuracy(c)) * foot;
        self.deliver(c, aim, accuracy, self.cross_speed(team));
    }

    /// A good crosser picks out a man: he looks up and puts the ball where
    /// the team-mate with most room in the box is going, rather than into
    /// the zone he was told to hit. A poor one just hits the zone.
    fn cross_pick(&self, c: usize, zone: (f32, f32)) -> (f32, f32) {
        let w = ((self.attr(c, |a| a.crossing) - 0.4) / 0.45).clamp(0.0, 1.0);
        if w <= 0.0 {
            return zone;
        }
        let team = self.agents[c].team;
        let goal = self.goal_centre(team);
        let keeper = self.keeper(1 - team).map(|k| self.pos(k));
        let mut best: Option<(f32, (f32, f32))> = None;
        for m in self.on_pitch(team) {
            if m == c || self.agents[m].slot.position == GK {
                continue;
            }
            let a = &self.agents[m];
            let spot = (a.x + a.vx * 0.6, a.y + a.vy * 0.6);
            if dist(spot, goal) > 15.0 || dist(spot, goal) < 3.0 {
                continue;
            }
            // Out of the keeper's reach, and as far from a defender as can be.
            if keeper.is_some_and(|k| dist(k, spot) < 3.5) {
                continue;
            }
            let room = self
                .on_pitch(1 - team)
                .into_iter()
                .filter(|&o| self.agents[o].slot.position != GK)
                .map(|o| dist(self.pos(o), spot))
                .fold(8.0f32, f32::min);
            if best.is_none_or(|b| room > b.0) {
                best = Some((room, spot));
            }
        }
        let Some((room, spot)) = best else { return zone };
        if room < 1.2 {
            return zone;
        }
        let k = 0.8 * w;
        (zone.0 + (spot.0 - zone.0) * k, zone.1 + (spot.1 - zone.1) * k)
    }

    /// Sends a cross (or a set-piece delivery) towards `aim`. A less
    /// accurate one lands further from where it was meant to.
    pub(super) fn deliver(&mut self, c: usize, aim: (f32, f32), accuracy: f32, speed: f32) {
        let team = self.agents[c].team;
        self.stats[team].passes += 1;
        let id = self.agents[c].player.id;
        self.an.player(id, team as u8).passes += 1;
        let from = self.ball_pos();
        let spread = 1.0 + CROSS_SPREAD() * (1.0 - accuracy).clamp(0.0, 1.0);
        let to = (aim.0 + self.rng.normal(0.0, f64::from(spread * 0.7)) as f32, aim.1 + self.rng.normal(0.0, f64::from(spread)) as f32);
        let d = dist(from, to).max(5.0);
        let ang = (to.1 - from.1).atan2(to.0 - from.0);
        let low = !self.throw && self.instr(team).cross_style == CrossStyle::Low && self.set_piece.is_none();
        let vel = if low {
            let v = physics::ground_speed(d, 11.0, self.friction());
            (v * ang.cos(), v * ang.sin(), 0.8)
        } else {
            let elev: f32 = if speed >= 21.0 {
                0.3
            } else if speed <= 15.5 {
                0.62
            } else {
                0.45
            };
            let v = physics::loft_speed(d, elev);
            (v * elev.cos() * ang.cos(), v * elev.cos() * ang.sin(), v * elev.sin())
        };
        // The keeper decides whether to come for it.
        self.claim = None;
        let def = 1 - team;
        if let Some(gk) = self.keeper(def) {
            let own = (self.own_goal_x(def), self.width() / 2.0);
            if !low && dist(to, own) < 11.0 {
                let style = match self.instr(team).cross_style {
                    CrossStyle::Floated => 1.15,
                    CrossStyle::Whipped => 0.7,
                    _ => 1.0,
                };
                let command = self.attr(gk, |a| a.aerial_command());
                if self.rng.chance(f64::from((0.15 + 0.4 * command) * style)) {
                    self.claim = Some(gk);
                }
            }
        }
        let claim = self.claim;
        let from_throw = self.throw;
        self.launch(c, vel, KickKind::Cross, None, to);
        if !low && !from_throw {
            let curve_skill = self.attr(c, |a| a.crossing);
            let dir_sign = if from.1 < self.width() / 2.0 { 1.0 } else { -1.0 };
            let mult = if self.instr(team).cross_style == CrossStyle::Whipped || self.set_piece.is_some() { 2.2 } else { 1.1 };
            self.apply_spin(physics::Spin::kick(vel.0, vel.1, dir_sign * curve_skill * mult * 13., -13., false));
        }
        self.claim = claim;
    }

    pub(super) fn shoot(&mut self, c: usize, header: bool) {
        let xg = if header { self.header_xg(c) } else { self.shot_xg(c) };
        self.shot_header = header;
        self.take_shot(c, xg, false);
    }

    /// Whether a ball struck like this would end up in the goal `team`
    /// attacks if nobody touched it.
    fn would_score(&self, mut b: BallBody, team: usize) -> bool {
        let gx = self.attack_goal_x(team);
        let mid = self.width() / 2.0;
        let mu = self.friction();
        for _ in 0..250 {
            let prev = b;
            b.step(0.02, mu);
            if (b.x - gx) * (prev.x - gx) <= 0.0 && (b.x - prev.x).abs() > 1e-6 {
                let t = (gx - prev.x) / (b.x - prev.x);
                let y = prev.y + (b.y - prev.y) * t;
                let z = prev.z + (b.z - prev.z) * t;
                return (y - mid).abs() < GOAL_WIDTH / 2.0 - 0.11 && z < GOAL_HEIGHT - 0.1;
            }
            if b.stopped() {
                return false;
            }
        }
        false
    }

    /// A shot: aimed at a spot in the goal and struck with an error that
    /// depends on the player, the pressure and the kind of chance.
    pub(super) fn take_shot(&mut self, c: usize, xg: f32, penalty: bool) {
        self.settle_shot(ShotEnd::Off);
        let team = self.agents[c].team;
        let header = std::mem::take(&mut self.shot_header);
        let free_kick = std::mem::take(&mut self.shot_free_kick);
        let first_time = std::mem::take(&mut self.first_time);
        let xg_stat = if penalty { xg } else { self.xg_stat(c, header, free_kick) };
        self.stats[team].shots += 1;
        self.stats[team].xg += xg_stat;
        let id = self.agents[c].player.id;
        {
            let pa = self.an.player(id, team as u8);
            pa.shots += 1;
            pa.xg += xg_stat;
        }
        let mut key_pass_idx = None;
        if let Some(a) = self.last_passer.filter(|&a| a != c && self.agents[a].team == team && !penalty) {
            let aid = self.agents[a].player.id;
            {
                let pa = self.an.player(aid, team as u8);
                pa.key_passes += 1;
                pa.xa += xg_stat;
            }
            if let Some(idx) = self.last_pass_idx {
                if let Some(pr) = self.an.passes.get_mut(idx).filter(|pr| pr.player == aid && usize::from(pr.team) == team) {
                    pr.key_pass = true;
                    pr.shot_xg = xg_stat;
                    key_pass_idx = Some(idx);
                }
            }
        }
        let from = self.ball_pos();
        let z0 = if header { self.bz.max(1.3) } else { 0.1 };
        let goal = self.goal_centre(team);
        let d = dist(from, goal).max(1.0);
        let finishing = self.attr(c, |a| a.finishing);
        let raw = if penalty {
            0.5 * finishing + 0.5 * self.attr_or(c, |a| a.penalty_taking, |a| a.finishing)
        } else if free_kick {
            self.attr_or(c, |a| a.free_kick_taking, |a| a.long_shots)
        } else if header {
            self.attr(c, |a| a.heading)
        } else if d > 18.0 {
            self.attr(c, |a| a.long_shots)
        } else {
            finishing
        };
        let skill = 0.85 * raw + 0.15 * self.attr_or(c, |a| a.technique, |a| a.finishing);
        let composure = self.attr(c, |a| a.composure);
        // The strike: from distance it is a long-range shooter's swing, from
        // close in a finisher's.
        let strike = if d > 18.0 { self.attr(c, |a| a.long_shots) } else { finishing };
        let power = 0.5 * strike + 0.5 * self.phys_attr(c, |a| a.strength);
        self.spend_action_energy(c, 0.75);
        let places = self.has(c, PlayerTrait::PlacesShots);
        let powers = self.has(c, PlayerTrait::PowersShots);
        // Which side, and how close to the post he dares.
        let keeper = self.keeper(1 - team);
        let kpos = keeper.map(|k| self.pos(k));
        let ky = kpos.map(|p| p.1).unwrap_or(goal.1);
        let mut side: f32 = if ky > goal.1 { -1.0 } else { 1.0 };
        // A cool finisher goes for the side the keeper has left; a poor one
        // as often as not hits it where he stands.
        let wrong = (0.25 + 0.4 * (0.6 - skill)).clamp(0.05, 0.5);
        if (ky - goal.1).abs() < 0.4 || self.rng.chance(f64::from(wrong)) {
            side = if self.rng.chance(0.5) { 1.0 } else { -1.0 };
        }
        let half = GOAL_WIDTH / 2.0;
        let off_line = kpos.map(|p| dist(p, goal)).unwrap_or(10.0);
        // Open goal when keeper is beaten, stranded far off line, or far out of position laterally.
        let open_goal = !header
            && !penalty
            && !free_kick
            && (kpos.is_none()
                || off_line > 7.5
                || (ky - goal.1).abs() > 2.6
                || kpos.is_some_and(|p| dist(p, goal) > d + 1.5));
        let pressure = self.pressure(c, 2.5).min(2.0);
        let close_tap_in = !header && !penalty && !free_kick && d < 9.5 && pressure < 0.4;
        // On open goals or clean close-range tap-ins, slot safely inside the open space instead of risking the post.
        let margin = if open_goal {
            (1.35 + 0.9 * (1.0 - skill)).clamp(1.2, 2.4)
        } else if close_tap_in {
            (0.95 + 1.1 * (1.0 - skill)).clamp(0.85, 2.1)
        } else if penalty {
            // From the spot he has time to pick his corner.
            (0.5 + 1.0 * (1.0 - skill) - if places { 0.15 } else { 0.0 }).clamp(0.4, 1.5)
        } else if header {
            // A header can't be steered into the corner like a shot with
            // the foot: he goes for the goal well inside the post.
            (0.8 + 1.2 * (1.0 - skill)).clamp(0.7, 2.0)
        } else {
            (0.45 + 1.5 * (1.0 - skill) - if places { 0.25 } else { 0.0 } + if powers { 0.3 } else { 0.0 }).clamp(0.3, 2.2)
        };
        // A penalty taker now and then goes down the middle, or attempts an audacious Panenka.
        let flair = self.attr(c, |a| a.flair);
        let panenka = penalty && flair >= 0.76 && composure >= 0.76 && self.rng.chance(0.09);
        let chip = !header
            && !penalty
            && !free_kick
            && !open_goal
            && off_line > 5.0
            && d < 22.0
            && composure >= 0.70
            && self.attr_or(c, |a| a.technique, |a| a.finishing) >= 0.70
            && self.rng.chance(0.32);
        let mut acro_power = 0.0f32;
        if header && self.bz >= 1.45 && flair >= 0.74 && self.move_attr(c, |a| a.agility) >= 0.72 {
            if self.rng.chance(0.009) {
                self.push_note(team, NoteKind::ScorpionKick { shooter: id });
                acro_power = 3.0;
            } else if self.rng.chance(0.045) {
                self.push_note(team, NoteKind::BicycleKick { shooter: id });
                acro_power = 3.5;
            }
        }
        if panenka {
            self.pending_panenka = Some(c);
        } else if chip {
            self.push_note(team, NoteKind::ChipShot { shooter: id });
        }
        let ty = if panenka || (penalty && self.rng.chance(0.1)) {
            goal.1
        } else {
            goal.1 + side * (half - margin)
        };
        let mut tz = if panenka {
            1.45
        } else if chip {
            2.05
        } else if open_goal || close_tap_in {
            self.rng.uniform(0.22, 0.72) as f32
        } else if penalty && self.rng.chance(0.3) {
            self.rng.uniform(1.2, 1.9) as f32
        } else if self.rng.chance(0.3) {
            self.rng.uniform(1.3, 2.0) as f32
        } else {
            self.rng.uniform(0.15, 1.0) as f32
        };
        let mut speed = if panenka {
            11.5
        } else if chip {
            13.5
        } else if header {
            // A header redirects the ball: part of its pace is the cross's.
            (8.0 + 6.0 * skill + 0.35 * self.body().speed3() + acro_power).min(24.0)
        } else if penalty {
            22.0 + 6.0 * power
        } else if open_goal && d < 12.0 {
            14.5 + 5.5 * skill
        } else {
            19.0 + 10.0 * power
        };
        if !header {
            if powers && !open_goal {
                speed += 2.0;
            }
            if places {
                speed -= 2.5;
            }
        }
        // The keeper off his line: lift it over him.
        if !header && !penalty && !free_kick && off_line > 9.0 && d > off_line + 7.0 && (self.has(c, PlayerTrait::LobsKeeper) || self.rng.chance(0.12)) {
            tz = 1.6;
            speed = (11.0 + 0.45 * d).min(24.0);
        }
        let dd = dist(from, (goal.0, ty)).max(1.0);
        if free_kick {
            // Up and over the wall, and down again.
            tz = self.rng.uniform(1.0, 2.1) as f32;
            for s in [27.0f32, 25.0, 23.0, 21.0, 19.0, 17.5] {
                speed = s;
                let lift = physics::lift_for(dd, z0, s, tz);
                if physics::height_after(TEN_YARDS(), z0, s, lift) > 2.25 {
                    break;
                }
            }
        }
        let floor_mult = if open_goal {
            0.18
        } else if close_tap_in {
            0.28
        } else {
            0.45
        };
        let mut sigma = (SHOT_ERROR() + 0.2 * (1.0 - skill)).max(SHOT_ERROR() * floor_mult)
            * (1.0 + 0.6 * pressure)
            * (1.2 - 0.35 * composure).max(0.55)
            * if penalty || free_kick { 1.0 } else { self.strike_foot(c) };
        if open_goal {
            sigma *= (0.48 - 0.16 * skill).clamp(0.28, 0.48);
        } else if close_tap_in {
            sigma *= (0.72 - 0.18 * skill).clamp(0.48, 0.72);
        }
        if header {
            // Getting over the ball and directing it is the heading skill.
            sigma *= 1.2 + 0.7 * (1.0 - raw);
        }
        if penalty {
            // From the spot, with all the time in the world.
            sigma *= 0.2;
        } else if free_kick {
            // A dead ball he has placed and stepped back from.
            sigma *= 0.5;
        }
        if first_time {
            sigma *= 1.3;
        }
        if powers && !open_goal {
            sigma *= 1.15;
        }
        if places {
            sigma *= 0.9;
        }
        // From outside the box a player shoots with his body set and a
        // full swing, so his miss at the goal grows far less than the
        // distance: real long shots are on target about as often as
        // shots from the edge of the box.
        sigma *= 1.0 + 0.012 * (d.min(16.5) - 10.0).max(0.0);
        if d > 16.5 {
            sigma *= (16.5 / d).powf(LONG_SHOT_SET());
        }
        let ang = (ty - from.1).atan2(goal.0 - from.0) + self.rng.normal(0.0, f64::from(sigma)) as f32;
        let lift_sd = if free_kick {
            0.3 * sigma
        } else if open_goal || close_tap_in || penalty {
            0.45 * sigma
        } else {
            0.6 * sigma
        };
        let vz = physics::lift_for(dd, z0, speed, tz) + self.rng.normal(0.0, f64::from(lift_sd)) as f32 * speed;
        self.bz = z0;
        let vel = (speed * ang.cos(), speed * ang.sin(), vz);
        let shot_spin = if !header && !penalty && places && d > 12.0 {
            let dir_sign = if from.1 < self.width() / 2.0 { 1.0 } else { -1.0 };
            dir_sign * self.attr(c, |a| a.finishing) * 1.4
        } else {
            0.0
        };
        let knuckle = !header && !places && !penalty && d > 20. && speed > 23. && self.agents[c].hx * ang.cos() + self.agents[c].hy * ang.sin() > 0.985;
        let top = if header || penalty {
            0.
        } else if places {
            -7.
        } else {
            5. + 11. * skill
        };
        let shot_spin = physics::Spin::kick(vel.0, vel.1, shot_spin * 14., top, knuckle);
        let on_target = self.would_score(BallBody { x: from.0, y: from.1, z: z0, vx: vel.0, vy: vel.1, vz: vel.2, spin: shot_spin }, team);
        let (minute, stoppage) = self.minute();
        let frame = if self.record { self.step / FRAME_EVERY } else { 0 };
        let at = self.frame(team, self.pos(c));
        let set_piece = match self.sp_record {
            Some((k, t)) if self.clock - t < 12.0 && self.an.set_pieces.get(k).is_some_and(|r| usize::from(r.team) == team) => Some(k),
            _ => None,
        };
        let assist = self.last_passer;
        self.launch(c, vel, KickKind::Shot, None, (goal.0, ty));
        self.apply_spin(shot_spin);
        self.last_passer = assist;
        self.shot =
            Some(LiveShot { shooter: c, team, xg: xg_stat, minute, stoppage, frame, on_target, header, penalty, at, set_piece, key_pass_idx, blocked: false });
        self.keeper_reacts(1 - team, penalty);
    }

    // ----- the ball carrier and the tackle --------------------------------------------

    /// Seconds a player who has just got the ball needs to read his
    /// options, before tempo and before a man arriving cuts it short: longer
    /// with his back to the way he plays and with nobody free, shorter for
    /// a good reader of the game, and less again for what he saw while the
    /// ball was on its way (`flight` seconds).
    fn look_time(&self, i: usize, flight: f32) -> f32 {
        let team = self.agents[i].team;
        let a = &self.agents[i];
        let dir = if team == 0 { 1.0 } else { -1.0 };
        let facing = (a.hx * dir).clamp(-1.0, 1.0);
        let turn = 1.0 + LOOK_TURN() * (1.0 - facing) / 2.0;
        let p = self.pos(i);
        let free = self
            .on_pitch(team)
            .into_iter()
            .filter(|&m| m != i && self.agents[m].slot.position != GK && dist(self.pos(m), p) < 40.0 && self.pressure(m, 5.0) < 0.3)
            .count()
            .min(3);
        let search = 1.0 + LOOK_SEARCH() * (1.0 - free as f32 / 3.0);
        let ant = self.anticipation(i);
        let read = 0.5 * self.attr(i, |a| a.decisions) + 0.5 * ant;
        let skill = (1.0 - LOOK_READ() * (read - 0.7)).max(0.4);
        (HOLD_TIME() * turn * search * skill - LOOK_SCAN() * ant * flight.min(2.5)).max(0.0)
    }

    /// Where a run with the ball towards `to` heads for. `to` is how far on
    /// he judged it, not where he stops: he looks up again after `look`
    /// seconds, still running. So he makes for a spot further along the same
    /// line, past all the ground he can cover by then and need to pull up in,
    /// or for the edge of the pitch if that comes first.
    pub(super) fn run_on(&self, c: usize, to: (f32, f32), look: f32) -> (f32, f32) {
        let (p, v) = (self.pos(c), self.max_speed(c));
        let (dx, dy) = (to.0 - p.0, to.1 - p.1);
        let d = dx.hypot(dy).max(0.1);
        let room = |at: f32, by: f32, end: f32| if by > 0.0 { (end - 1.5 - at) / by } else if by < 0.0 { (at - 1.5) / -by } else { f32::MAX };
        let left = room(p.0, dx, self.length()).min(room(p.1, dy, self.width()));
        let on = ((v * look + v * v / (2.0 * BRAKING)) / d).min(left).max(1.0);
        (p.0 + dx * on, p.1 + dy * on)
    }

    /// Where a player who has just got the ball takes his first touch
    /// while he makes his first choice, `look` seconds from now: into the
    /// space, as he sees it. Each way he could take it is worth what the
    /// spot is worth to him, against the chance a man is on him there
    /// before he has looked up, as keeping the ball is judged in `decide`.
    /// Carrying it on the way he is going he keeps his stride for the whole
    /// look; turning out of it, with his momentum to kill first, he takes
    /// it a step. A keeper stands where he is.
    fn settle_spot(&self, i: usize, look: f32) -> Option<(f32, f32)> {
        let a = &self.agents[i];
        if a.slot.position == GK {
            return None;
        }
        let (p, team) = ((a.x, a.y), a.team);
        let speed = a.vx.hypot(a.vy);
        // His pace over the look, and the ground he needs to pull up in:
        // he is not braking for the spot while he is still looking.
        let stride = speed * look * SETTLE_STRIDE() + speed * speed / (2.0 * BRAKING);
        let own_worth = self.threat(team, p) + KEEP_VALUE;
        let opps: Vec<(usize, f32)> = self.on_pitch(1 - team).into_iter().filter(|&o| self.agents[o].beaten_timer <= 0.0).map(|o| (o, self.blind_side(i, o))).collect();
        let (l, w) = (self.length(), self.width());
        let going = a.vy.atan2(a.vx);
        let mut best: Option<(f32, (f32, f32))> = None;
        for k in 0..SETTLE_WAYS {
            let turn = k as f32 * std::f32::consts::TAU / SETTLE_WAYS as f32;
            let step = SETTLE_STEP().max(stride * turn.cos());
            let (sin, cos) = (going + turn).sin_cos();
            let s = (p.0 + cos * step, p.1 + sin * step);
            if s.0 < 1.0 || s.0 > l - 1.0 || s.1 < 1.0 || s.1 > w - 1.0 {
                continue;
            }
            let ready = look.max(self.reach_time(i, s, 0.0));
            // When the first man is there, read as `arrival` reads a man
            // coming at a carrier: from how fast he is closing on the spot.
            let man = opps
                .iter()
                .map(|&(o, blind)| {
                    let b = &self.agents[o];
                    let (dx, dy) = (s.0 - b.x, s.1 - b.y);
                    let d = dx.hypot(dy).max(0.1);
                    let closing = (b.vx * dx + b.vy * dy) / d;
                    ((d - HURRY_REACH()).max(0.0) / closing.max(HURRY_SETOFF()) + b.busy.max(0.0)) * blind
                })
                .fold(f32::MAX, f32::min);
            // How near the closest man is by then, on the scale `decide`
            // uses for a man about to close the carrier down.
            let lost = (1.0 - (man - ready) * CARRY_PACE() / HOLD_ROOM()).clamp(0.0, 1.0);
            let worth = (self.threat(team, s) + KEEP_VALUE) * (1.0 - 0.7 * lost) - 0.5 * lost * (self.threat(1 - team, s) + POSS_WORTH() * own_worth);
            if best.is_none_or(|b| worth > b.0) {
                best = Some((worth, s));
            }
        }
        best.map(|b| b.1)
    }

    /// How much later than he will the carrier `c` thinks `o` gets to him,
    /// from 1 up: a man coming from behind his back who he has not seen.
    fn blind_side(&self, c: usize, o: usize) -> f32 {
        let (a, b) = (&self.agents[c], &self.agents[o]);
        let (dx, dy) = (a.x - b.x, a.y - b.y);
        // Facing away from him: the carrier's heading against the line to the man.
        let towards = -(a.hx * dx + a.hy * dy) / dx.hypot(dy).max(0.1);
        if towards >= 0.0 {
            return 1.0;
        }
        let blind = HURRY_BLIND() * (1.0 - self.anticipation(c)).max(0.);
        1.0 + blind * -towards * (1. - self.recalls_marker(c, o))
    }

    /// Seconds until the nearest opponent can get a foot to the carrier's
    /// ball, as the carrier reads it: how far each man is, how fast he is
    /// closing, and whether he comes from where the carrier can see him.
    fn arrival(&self, c: usize) -> f32 {
        let a = &self.agents[c];
        let (team, p) = (a.team, (a.x, a.y));
        let mut best = f32::MAX;
        for o in self.on_pitch(1 - team) {
            let b = &self.agents[o];
            if b.beaten_timer > 0.0 {
                continue;
            }
            let (dx, dy) = (p.0 - b.x, p.1 - b.y);
            let d = dx.hypot(dy).max(0.1);
            let gap = (d - HURRY_REACH()).max(0.0);
            let closing = ((b.vx - a.vx) * dx + (b.vy - a.vy) * dy) / d;
            let t = gap / closing.max(HURRY_SETOFF()) + b.busy.max(0.0);
            best = best.min(t * self.blind_side(c, o));
        }
        best
    }

    pub(super) fn carrier_step(&mut self, c: usize) {
        self.decision_timer -= DT;
        let team = self.agents[c].team;
        if self.guard == Some(c) {
            // Standing over a dead ball.
            let p = self.pos(c);
            let a = &mut self.agents[c];
            a.tx = p.0;
            a.ty = p.1;
            a.tspeed = 0.0;
            a.want_burst = false;
            if self.decision_timer <= 0.0 {
                self.decide(c);
            }
            return;
        }
        // A man coming at him hurries the next choice: he makes it before
        // the man gets there, the cooler the head the later.
        let arrive = self.arrival(c);
        if arrive < self.decision_timer {
            let cool = (HURRY_USE() + HURRY_COOL() * (self.attr(c, |a| a.composure) - 0.7)).clamp(0.2, 1.0);
            self.decision_timer = self.decision_timer.min((arrive * cool).max(HURRY_MIN()));
        }
        if self.decision_timer <= 0.0 {
            self.decide(c);
            if self.ball != Ball::Held(c) {
                return;
            }
        }
        // Carry the ball towards the dribble target, or shield it. Before his
        // first decision he has none: his first touch takes it a step on the
        // way he was going and away from the men near him, and he settles
        // it there while he looks up. Running on with it, towards goal or
        // anywhere else, is a choice he makes in `decide`, where the men in
        // his way are weighed.
        let undecided = self.dribble_target.is_none();
        let target = self.dribble_target.or(self.settle_to).unwrap_or_else(|| self.pos(c));
        let effort = self.effort_mode(c);
        let p = self.pos(c);
        // Open-space "knock & run": when there are acres of grass ahead, a carrier
        // pushes the ball forward and sprints (~85-92% max speed) instead of jogging
        // at close-control dribble pace. Once a defender closes within ~5m, he slows
        // back to close control.
        let td = dist(p, target).max(0.1);
        let probe = (p.0 + (target.0 - p.0) / td * 16.0, p.1 + (target.1 - p.1) / td * 16.0);
        let mut space_ahead = 16.0_f32;
        for o in self.on_pitch(1 - team) {
            if self.agents[o].beaten_timer > 0.0 {
                continue;
            }
            let op = self.pos(o);
            let (lane, t) = segment_distance(op, p, probe);
            if lane < 3.4 && t > 0.0 {
                space_ahead = space_ahead.min(t * 16.0);
            }
        }
        let drib = self.attr(c, |a| a.dribbling);
        let pace = self.attr(c, |a| a.pace);
        let close_fac = CARRY_SPEED() + 0.25 * drib;
        let open_fac = (0.82 + 0.11 * (0.5 * drib + 0.5 * pace)).clamp(close_fac, 0.94);
        let openness = if undecided { 0.0 } else { ((space_ahead - 5.0) / 8.0).clamp(0.0, 1.0) };
        let mut speed = self.max_speed(c) * (close_fac + (open_fac - close_fac) * openness);
        if undecided {
            // He does not speed up before he has chosen to run on with it,
            // nor pull up to think: he keeps the pace he took it at.
            speed = speed.max(self.agents[c].vx.hypot(self.agents[c].vy).min(self.max_speed(c)));
        }
        // A defender standing in the way slows the carrier to a shuffle.
        // Only a man in front of him, in the way he is going, does that: one
        // running at his shoulder is a race, not a wall.
        let blocked = self.on_pitch(1 - team).into_iter().any(|o| {
            let op = self.pos(o);
            let od = dist(op, p);
            let ahead = ((op.0 - p.0) * (target.0 - p.0) + (op.1 - p.1) * (target.1 - p.1)) / (od.max(0.1) * td);
            od < 2.5 && ahead > BLOCK_CONE() && self.agents[o].beaten_timer <= 0.0
        });
        if blocked {
            speed *= 0.35;
        } else if effort < 0 && self.agents[c].burst < 0.06 {
            speed = speed.min((energy::SPRINT_SPEED() - 0.15).max(2.5));
        }
        // A keeper with the ball in his hands walks.
        let keeper_hold = self.carry.hands;
        if keeper_hold {
            speed = speed.min(2.5);
        }
        // A touch that ran a stride too far: he goes after his own ball.
        let mut target = target;
        if let Some((bx, by, pace)) = self.chasing_touch(c) {
            target = (bx, by);
            speed = speed.max(pace + 0.6).min(self.max_speed(c));
        }
        let (l, w) = (self.length(), self.width());
        let sprint_thr = energy::SPRINT_SPEED();
        let a = &mut self.agents[c];
        a.tx = target.0.clamp(1.0, l - 1.0);
        a.ty = target.1.clamp(1.0, w - 1.0);
        if keeper_hold {
            a.tx = if a.team == 0 { a.tx.min(16.) } else { a.tx.max(l - 16.) };
            a.ty = a.ty.clamp(w * 0.5 - 19., w * 0.5 + 19.);
        }
        a.tspeed = speed;
        a.want_burst = !blocked && !keeper_hold && effort >= 0 && speed > sprint_thr * 0.92;
    }

    /// Where a challenger stands against the man on the ball: 0 front-on,
    /// between him and the goal; 1 from the side; 2 from behind.
    fn challenge_side(&self, o: usize, c: usize) -> usize {
        let p = self.pos(c);
        let g = self.goal_centre(self.agents[c].team);
        let op = self.pos(o);
        let (od, gd) = (dist(op, p).max(0.1), dist(p, g).max(0.1));
        let cos = ((op.0 - p.0) * (g.0 - p.0) + (op.1 - p.1) * (g.1 - p.1)) / (od * gd);
        if cos > 0.5 {
            0
        } else if cos < -0.3 {
            2
        } else {
            1
        }
    }

    /// How loose the ball is on its carrier: low with it under his body,
    /// higher while he is still bringing it under control, and higher when
    /// he runs with it and it is a stride ahead of him.
    pub(super) fn exposure(&self, c: usize) -> f32 {
        let a = &self.agents[c];
        let speed = (a.vx * a.vx + a.vy * a.vy).sqrt();
        let since = self.clock - self.held_at;
        // Loosest as it arrives, then under his body as he settles it.
        let settling = (1.0 - since / SETTLE_TIME()).clamp(0.0, 1.0);
        let control = settling * (0.1 + 0.45 * (1.0 - self.attr(c, |x| x.first_touch)) + self.touch_loose);
        let run = ((speed - 2.0) / 4.0).clamp(0.0, 1.0) * (0.6 - 0.35 * self.attr(c, |x| x.dribbling));
        (0.12 + control + run + self.carry_exposure(c)).clamp(0.05, 1.0)
    }

    /// The chance `o` gets a toe to the ball at `c`'s feet and knocks it
    /// away: his timing against how well the man keeps it, how loose it is
    /// on him, whether it is on `o`'s side of the man or behind his body,
    /// and how far `o` has to stretch.
    fn poke_odds(&self, o: usize, c: usize, expo: f32, ball_gap: f32) -> f32 {
        let timing = 0.6 * self.attr(o, |a| a.tackling) + 0.4 * self.anticipation(o);
        let keep = 0.6 * self.attr(c, |a| a.dribbling) + 0.4 * self.phys_attr(c, |a| a.balance);
        let shown = (dist(self.pos(o), self.pos(c)) - ball_gap).clamp(-0.6, 0.6);
        POKE_WIN() + 0.5 * (timing - keep) + 0.4 * (expo - 0.3) + POKE_SHOWN() * shown - COMMIT_REACH() * (ball_gap - 1.0).max(0.0)
    }

    /// The chance `o` knocks `c` off the ball, shoulder to shoulder.
    fn shoulder_odds(&self, o: usize, c: usize) -> f32 {
        let body = |i: usize| 0.6 * self.phys_attr(i, |a| a.strength) + 0.4 * self.phys_attr(i, |a| a.balance);
        SHOULDER_WIN() + 0.8 * (body(o) - body(c))
    }

    /// Whether `o` is the last defender between the carrier and the goal.
    fn last_man(&self, o: usize, c: usize) -> bool {
        let own = self.goal_centre(self.agents[c].team);
        let cd = dist(self.pos(c), own);
        !self.on_pitch(self.agents[o].team).into_iter().any(|m| m != o && self.agents[m].slot.position != GK && dist(self.pos(m), own) < cd - 1.0)
    }

    pub(super) fn challenges(&mut self, c: usize) {
        let team = self.agents[c].team;
        let p = self.pos(c);
        // Nobody may challenge the taker of a dead ball, or a keeper with
        // the ball in their hands. A man who has just received it can be
        // challenged at once: how loose his first touch is decides it.
        if self.guard == Some(c) || self.carry.hands {
            return;
        }
        let pressing = f32::from(self.instr(1 - team).pressing) / 100.0;
        // A keeper rushing out can smother the ball at an attacker's feet.
        if let Some(k) = self.keeper(1 - team) {
            if dist(self.pos(k), self.ball_pos()) < 1.45 && self.agents[k].busy <= 0. && self.agents[k].tackle_cd <= 0.0 && self.in_box(1 - team, self.pos(k)) {
                self.agents[k].tackle_cd = 1.5;
                self.mark_move(k, MoveKind::Tackle, Some(c));
                if self.record {
                    if let Some(m) = self.moves.last_mut() {
                        m.save = Some(Save::Spread);
                    }
                }
                self.spend_action_energy(k, 0.8);
                let win = (0.3 + 0.45 * self.attr(k, |a| a.one_on_ones) - 0.2 * self.attr(c, |a| a.composure)).clamp(0.05, 0.9);
                if self.rng.chance(f64::from(win)) {
                    self.agents[k].stats.rating += 0.2;
                    self.secure(k, Save::Smother);
                    self.decision_timer = 2.0;
                    return;
                }
            }
        }
        // A defender within reach of the carrier is in a duel with him. He
        // jockeys and picks his moment: he goes in once when he judges the
        // ball there to win (a heavy touch, the man turning with it, a
        // stretch to reach it), sooner with cover behind him or when the man
        // is getting past him, later as the last man or in his own box. He
        // reads the duel once, as it starts, and a poor reader misjudges it.
        // Until he goes in he can change his mind every moment. Short of
        // going in he can stay on his feet and poke at the ball or put his
        // shoulder in: of the three he picks the one whose chance is
        // furthest above what he wants to see for it, or none.
        let cpos = p;
        let (cvx, cvy) = (self.agents[c].vx, self.agents[c].vy);
        // The goal the carrier attacks and the challengers defend.
        let own = self.goal_centre(team);
        let turning = {
            let t = &self.agents[c];
            let (dx, dy) = (t.tx - t.x, t.ty - t.y);
            let (sp, td) = (cvx.hypot(cvy), dx.hypot(dy));
            if sp > 1.0 && td > 0.3 {
                ((1.0 - (cvx * dx + cvy * dy) / (sp * td)) / 2.0).clamp(0.0, 1.0)
            } else {
                0.0
            }
        };
        for o in self.on_pitch(1 - team) {
            let ball_gap = dist(self.pos(o), self.ball_pos());
            let gap = dist(self.pos(o), p).min(ball_gap + 0.4);
            if self.agents[o].engage.is_some_and(|e| e != c) || gap > 2.5 {
                self.agents[o].engage = None;
            }
            if self.agents[o].slot.position == GK || gap > 1.8 || ball_gap > 2.05 {
                continue;
            }
            let read = 0.5 * self.attr(o, |a| a.decisions) + 0.5 * self.anticipation(o);
            if self.agents[o].engage.is_none() {
                let err = self.rng.normal(0.0, f64::from(COMMIT_MISREAD() * (1.1 - read).max(0.1))) as f32;
                let a = &mut self.agents[o];
                a.engage = Some(c);
                a.engage_err = err;
                a.engage_at = self.clock;
            }
            if self.agents[o].tackle_cd > 0.0 || self.agents[o].beaten_timer > 0.0 || self.agents[o].busy > 0.0 {
                continue;
            }
            // Where he comes from: front-on (between the man and the goal),
            // from the side, or from behind.
            let side = self.challenge_side(o, c);
            // How loose the ball is on the carrier right now: a heavy touch
            // and a man changing direction with it both show it.
            let expo = (self.exposure(c) + COMMIT_TURN() * turning).min(1.0);
            let aggression = self.attr(o, |a| a.aggression);
            let tackle = self.attr(o, |a| a.tackling);
            let tricks = if self.has(c, PlayerTrait::TriesTricks) { 0.04 } else { 0.0 };
            let evade = 0.5 * self.attr(c, |a| a.dribbling) + 0.3 * self.phys_attr(c, |a| a.balance) + 0.2 * self.phys_attr(c, |a| a.strength) + tricks;
            let reach = COMMIT_REACH() * (gap - 1.0).max(0.0);
            let (mut t_mult, mut f_mult) = self.tackle_lean(o);
            if let Some(x) = self.opp_order(c) {
                let (t, f) = match x.tackle.signum() {
                    1 => (1.3, 1.3),
                    -1 => (0.75, 0.7),
                    _ => (1.0, 1.0),
                };
                t_mult *= t;
                f_mult *= f;
            }
            let pds_o = self.pds_behavior(o);
            t_mult *= pds_o.duel_commit;
            f_mult *= pds_o.foul_risk;
            let mut eager = t_mult * TACKLE_RATE();
            if self.instr(team).advanced.play_for_set_pieces && self.to_frac(team, p.0) > 0.6 {
                // Attackers going down easily win more free kicks.
                f_mult *= 1.3;
            }
            if self.has(c, PlayerTrait::WindsUpOpponents) {
                f_mult *= 1.15;
            }
            // Dark-arts directives: provoking a booked/hot-headed opponent, roughing up, reckless hunting, or drawing fouls.
            let oid = self.agents[o].player.id;
            let cid = self.agents[c].player.id;
            let provoked = self.beh(c).provoke_player == Some(oid) || self.beh(c).isolate_player == Some(oid);
            if provoked {
                let comp = self.attr(o, |a| a.composure);
                let disc = if self.agents[o].player.discipline > 0 { f32::from(self.agents[o].player.discipline) / 100.0 } else { 0.5 };
                let hothead = (1.38 - 0.55 * comp - 0.38 * disc).clamp(0.32, 1.35);
                eager *= 1.0 + 0.55 * hothead;
                f_mult *= 1.0 + 0.68 * hothead;
                self.agents[o].fitness = (self.agents[o].fitness - 0.004 * hothead).max(MIN_ENERGY());
                let cap = energy_cap(self.agents[o].fitness);
                self.agents[o].burst = (self.agents[o].burst - 0.015 * hothead).max(0.0).min(cap);
            }
            if self.beh(c).draw_fouls && self.to_frac(team, p.0) > 0.52 {
                f_mult *= 1.42;
            }
            let rough = self.beh(o).rough_up_player == Some(cid);
            let reckless = self.beh(o).reckless_player == Some(cid);
            if reckless {
                eager *= 1.78;
                f_mult *= 2.35;
            } else if rough {
                eager *= 1.42;
                f_mult *= 1.55;
            }
            // His read of the duel: the chance he comes away with the ball,
            // and the chance he only brings the man down.
            let angle = match side {
                0 => 1.0,
                1 => 0.5 + 0.5 * FOUL_BEHIND(),
                _ => FOUL_BEHIND(),
            };
            let seen_win = 0.55 + 0.6 * (tackle - evade) + 0.4 * (expo - 0.3) + [0.05, 0.0, -0.1][side] - reach + self.agents[o].engage_err;
            let seen_foul = (0.12 + 0.12 * aggression - 0.1 * tackle).max(0.03) * angle * (1.25 - 0.6 * expo);
            // What he needs to see before he goes in.
            let mut bar = COMMIT_BAR() + read * seen_foul - COMMIT_RASH() * (aggression - 0.5) - COMMIT_PRESS() * (pressing - 0.5);
            if self.last_man(o, c) {
                bar += COMMIT_CARE();
            }
            if self.in_box(1 - team, p) {
                bar += 0.7 * COMMIT_CARE();
            }
            // Cover: a team-mate goal-side of him, close enough to step in
            // if he is beaten.
            let op = self.pos(o);
            let od = dist(op, own);
            let covered = self
                .on_pitch(1 - team)
                .into_iter()
                .any(|m| m != o && self.agents[m].slot.position != GK && dist(self.pos(m), own) < od && dist(self.pos(m), op) < COVER_REACH());
            if covered {
                bar -= COMMIT_COVER();
            }
            // The man going past him: level or beyond him and running at
            // goal, it is now or never.
            let cd = dist(cpos, own).max(0.1);
            let at_goal = (cvx * (own.0 - cpos.0) + cvy * (own.1 - cpos.1)) / cd;
            if side > 0 && at_goal > 1.5 {
                bar -= COMMIT_PAST();
            }
            // He does not jockey for ever.
            bar -= COMMIT_PATIENCE() * (self.clock - self.agents[o].engage_at);
            bar -= COMMIT_LEAN() * eager.max(0.05).ln();
            let stake = LIGHT_STAKE() * (bar - COMMIT_BAR() - read * seen_foul) - LIGHT_DANGER() * self.threat(team, p);
            let light_foul = read * seen_foul * if self.in_box(1 - team, p) { LIGHT_PENALTY() } else { 1.0 };
            let body = dist(op, p);
            let err = self.agents[o].engage_err;
            let (mut act, mut over) = (Challenge::Tackle, seen_win - bar);
            if ball_gap < POKE_REACH() {
                let o_over = self.poke_odds(o, c, expo, ball_gap) + err - (POKE_BAR() + light_foul * POKE_FOUL() + stake);
                if o_over > over {
                    (act, over) = (Challenge::Poke, o_over);
                }
            }
            if body < SHOULDER_REACH() && side < 2 {
                let o_over = self.shoulder_odds(o, c) + err - (SHOULDER_BAR() + light_foul * SHOULDER_FOUL() + stake);
                if o_over > over {
                    (act, over) = (Challenge::Shoulder, o_over);
                }
            }
            if over < 0.0 {
                continue;
            }
            self.agents[o].engage_at = self.clock;
            // Defenders take more care inside their own box.
            let in_box = self.in_box(1 - team, p);
            count(4);
            if TRACE.load(std::sync::atomic::Ordering::Relaxed) {
                eprintln!("  {:.1} TACKLE", self.clock);
            }
            self.agents[o].tackle_cd = 2.5;
            if act != Challenge::Shoulder {
                self.mark_move(o, MoveKind::Tackle, Some(c));
            }
            let work = if act == Challenge::Tackle { 1.0 } else { 0.35 };
            self.spend_action_energy(o, work);
            self.spend_action_energy(c, 0.7 * work);
            // Counter-risk of DrawFouls: diving in front of a strict referee can earn a booking!
            if self.beh(c).draw_fouls && self.to_frac(team, p.0) > 0.58 {
                let strict = f32::from(self.cond.referee_strictness) / 100.0;
                if self.rng.chance(f64::from(0.035 + 0.055 * strict)) {
                    let cid = self.agents[c].player.id;
                    self.push_note(team, NoteKind::Simulation { player: cid, booked: true });
                    self.book(c);
                    self.begin_restart(RestartKind::FreeKick, 1 - team, p, None, 20.0);
                    self.place_for_restart();
                    return;
                }
            }
            // From behind he goes through the man more often than the ball;
            // a ball he can see is a clean tackle.
            // In his own box, on a booking, or as the last man, a defender mostly
            // stays on his feet: he blocks and jockeys rather than going to
            // ground. How often depends on how well he reads it and keeps
            // his head, so a rash or poor one still dives in and gives away
            // the penalty. On his feet he rarely fouls, and wins it less.
            let mut on_feet = 0.0f32;
            if !rough && !reckless {
                let head = 0.5 * self.attr(o, |a| a.decisions) + 0.5 * self.attr(o, |a| a.composure);
                if in_box {
                    on_feet = (BOX_STAND() + BOX_STAND_READ() * head).min(0.97);
                }
                if self.agents[o].yellow > 0 {
                    on_feet = on_feet.max((BOOKED_STAND() + BOX_STAND_READ() * head).min(0.95));
                }
                if !in_box && self.denied_clear_chance(o, c) {
                    // Bring him down here and he walks: a defender who sees
                    // that tries to stay with him instead.
                    on_feet = on_feet.max((LAST_MAN_STAND() + BOX_STAND_READ() * head).min(0.95));
                }
            }
            let standing = on_feet > 0.0 && self.rng.chance(f64::from(on_feet));
            let foul = (0.12 + 0.12 * aggression - 0.1 * tackle).max(0.03)
                * angle
                * (1.25 - 0.6 * expo)
                * match act {
                    Challenge::Tackle => 1.0f32,
                    Challenge::Poke => POKE_FOUL(),
                    Challenge::Shoulder => SHOULDER_FOUL(),
                }
                .min(if standing { STAND_FOUL() } else { 1.0 })
                * f_mult
                * FOUL_RATE()
                * self.whistle(1 - team);
            let roll = self.rng.f64() as f32;
            if roll < foul {
                let (oid, oteam) = (self.agents[o].player.id, self.agents[o].team as u8);
                self.an.player(oid, oteam).tackles_attempted += 1;
                self.foul(o, c);
                return;
            }
            let careful = if standing { STAND_WIN() } else { 0.0 };
            if act == Challenge::Shoulder {
                // Both lose some of their stride. If he is the stronger the
                // man is knocked off the ball and it runs on free; if not,
                // he comes off it second best himself.
                let won = self.rng.chance(f64::from(clamp01(self.shoulder_odds(o, c) - careful)));
                for i in [o, c] {
                    self.agents[i].vx *= 0.8;
                    self.agents[i].vy *= 0.8;
                }
                self.agents[o].tackle_cd = SHOULDER_AGAIN();
                if won {
                    self.agents[c].busy = 0.35;
                    self.agents[c].tackle_cd = 0.8;
                    self.loose_ball(None, (self.bvx, self.bvy, self.bvz));
                } else {
                    self.agents[o].busy = 0.2;
                }
                return;
            }
            let win = if act == Challenge::Poke {
                clamp01(self.poke_odds(o, c, expo, ball_gap) - careful)
            } else {
                clamp01(0.55 + 0.6 * (tackle - evade) + 0.4 * (expo - 0.3) + [0.05, 0.0, -0.1][side] - reach - careful)
            };
            if self.rng.chance(f64::from(win)) {
                let (oid, oteam) = (self.agents[o].player.id, self.agents[o].team as u8);
                self.an.player(oid, oteam).tackles_attempted += 1;
                let (cid, cteam) = (self.agents[c].player.id, self.agents[c].team as u8);
                self.an.player(cid, cteam).dribbles_attempted += 1;
                // Hospital pass: receiver immediately dispossessed/clattered after a risky short pass.
                if let Some((hp_passer, hp_recv, hp_exp)) = self.last_hospital {
                    if hp_recv == c && self.clock <= hp_exp && self.agents[hp_passer].team == team {
                        let pid = self.agents[hp_passer].player.id;
                        self.push_note(team, NoteKind::HospitalPass { passer: pid, victim: cid });
                    }
                    self.last_hospital = None;
                }
                // A tackle, as the statisticians count it: the ball taken
                // off the man, whoever ends up with it.
                self.stats[1 - team].tackles += 1;
                self.record_action(o, ActionKind::Tackle);
                let tackle_min = self.minute_now();
                if let Some(dm) = self
                    .an
                    .decisions
                    .iter_mut()
                    .rev()
                    .take(6)
                    .find(|d| d.actor_id == cid && d.action == super::analysis::DecisionAction::Dribble && d.minute.abs_diff(tackle_min) <= 1)
                {
                    dm.succeeded = false;
                }
                self.agents[o].stats.rating += 0.1;
                self.agents[c].stats.rating -= 0.03;
                if rough || reckless {
                    // Heavy physical treatment wears down and rattles the target even on clean hits.
                    self.agents[c].fitness = (self.agents[c].fitness - if reckless { 0.022 } else { 0.012 }).max(MIN_ENERGY());
                    let cap = energy_cap(self.agents[c].fitness);
                    self.agents[c].burst = (self.agents[c].burst - if reckless { 0.08 } else { 0.04 }).max(0.0).min(cap);
                    self.agents[c].stats.rating -= 0.04;
                }
                if act == Challenge::Poke {
                    // Toed away, more or less the way his foot went through it.
                    self.agents[c].tackle_cd = 0.8;
                    self.agents[c].busy = 0.25;
                    self.agents[o].tackle_cd = 0.5;
                    let ang = (self.by - op.1).atan2(self.bx - op.0) + self.rng.normal(0.0, 0.6) as f32;
                    let sp = self.rng.uniform(3.0, 7.0) as f32;
                    self.loose_ball(Some(o), (sp * ang.cos(), sp * ang.sin(), 0.0));
                    return;
                }
                self.agents[c].beaten_timer = 1.0;
                self.agents[c].tackle_cd = 1.5;
                self.agents[c].busy = 0.5;
                if self.rng.chance(0.6) {
                    self.give_ball(o);
                } else {
                    // Knocked away from both of them.
                    let ang = self.rng.uniform(0.0, std::f64::consts::TAU) as f32;
                    let sp = self.rng.uniform(3.0, 7.0) as f32;
                    self.agents[o].busy = 0.3;
                    self.loose_ball(Some(o), (sp * ang.cos(), sp * ang.sin(), 0.0));
                }
                self.maybe_injure(c, if reckless { 0.014 } else if rough { 0.006 } else { 0.002 });
                return;
            }
            if act == Challenge::Poke {
                // He missed it, but he is still on his feet, a step behind.
                self.agents[o].beaten_timer = 0.3;
                self.agents[o].tackle_cd = POKE_AGAIN();
                self.agents[o].busy = 0.2;
                let (oid, oteam) = (self.agents[o].player.id, self.agents[o].team as u8);
                self.an.player(oid, oteam).tackles_attempted += 1;
                return;
            }
            if !self.rng.chance(f64::from(clamp01(BEATEN() + 0.6 * (evade - tackle)))) {
                // Neither wins it: the defender stays on his feet and in
                // the way, and the carrier has to think again.
                // Late-game corner-flag shielding when protecting a narrow lead.
                let cp = self.pos(c);
                let mid_y = self.width() / 2.0;
                if self.clock >= 84.0 * 60.0
                    && self.goals[team] == self.goals[1 - team] + 1
                    && self.to_frac(team, cp.0) >= 0.86
                    && (cp.1 - mid_y).abs() >= 22.0
                    && self.phys_attr(c, |a| a.strength) >= 0.62
                    && self.clock - self.last_flavour_note >= 8.0
                {
                    let cid = self.agents[c].player.id;
                    self.push_note(team, NoteKind::CornerShielding { player: cid });
                    self.last_flavour_note = self.clock;
                }
                self.agents[o].tackle_cd = 1.2;
                self.agents[c].busy = 0.25;
                self.decision_timer = self.decision_timer.min(0.2);
                return;
            }
            // Beaten: he is left behind for a moment.
            self.agents[o].beaten_timer = 0.8;
            self.agents[o].tackle_cd = 3.0;
            self.agents[o].busy = 0.6;
            self.agents[c].stats.rating += 0.03;
            let (oid, oteam) = (self.agents[o].player.id, self.agents[o].team as u8);
            self.an.player(oid, oteam).tackles_attempted += 1;
            let (cid, cteam) = (self.agents[c].player.id, self.agents[c].team as u8);
            {
                let pa = self.an.player(cid, cteam);
                pa.dribbles += 1;
                pa.dribbles_attempted += 1;
            }
            // Flair 1v1 take-on highlights: Nutmeg or Cruyff turn.
            let flair = self.attr(c, |a| a.flair);
            let tricks = self.has(c, PlayerTrait::TriesTricks);
            let drib = self.attr(c, |a| a.dribbling);
            if (flair >= 0.70 || tricks) && drib >= 0.66 && self.clock - self.last_flavour_note >= 4.0 {
                let megs_p = if tricks { 0.16 } else { 0.10 };
                if self.rng.chance(megs_p) {
                    self.agents[c].stats.rating += 0.08;
                    self.push_note(team, NoteKind::Nutmeg { attacker: cid, defender: oid });
                    self.last_flavour_note = self.clock;
                } else if self.to_frac(team, self.agents[c].x) >= 0.72
                    && self.move_attr(c, |a| a.agility) >= 0.70
                    && self.rng.chance(0.09)
                {
                    self.agents[c].stats.rating += 0.06;
                    self.push_note(team, NoteKind::CruyffTurn { attacker: cid, defender: oid });
                    self.last_flavour_note = self.clock;
                }
            }
            return;
        }
    }

    /// How readily today's referee gives fouls against `offender_team`:
    /// his whistle and, for a referee the crowd gets to, which side is at home.
    fn whistle(&self, offender_team: usize) -> f32 {
        if !self.referee_has_style() {
            return 1.0;
        }
        let r = &self.cond.referee;
        let fussy = 1.0 + WHISTLE_RANGE() * (f32::from(r.whistle) - 50.0) / 50.0;
        let bias = HOME_BIAS_FOULS() * (f32::from(r.home_bias) - 50.0) / 50.0;
        let lean = if !self.cond.home_advantage {
            1.0
        } else if offender_team == 1 {
            1.0 + bias
        } else {
            1.0 - bias
        };
        (fussy * lean).max(0.3)
    }

    /// Whether a foul on `victim` denied an obvious goal-scoring chance,
    /// judged the way the Laws ask: how far from goal he was, whether he
    /// was going towards it with the ball, and whether anybody (the keeper
    /// included, if he would have got to the ball first) could still have
    /// stopped him. A defender level with him or just behind who would
    /// have caught him before he could shoot means no clear chance, however
    /// few men were goal-side.
    fn denied_clear_chance(&self, offender: usize, victim: usize) -> bool {
        let team = self.agents[offender].team;
        let vteam = 1 - team;
        let spot = self.pos(victim);
        let goal = self.goal_centre(vteam);
        let d = dist(spot, goal).max(0.1);
        if d > DOGSO_MAX_DIST() {
            return false;
        }
        let (ux, uy) = ((goal.0 - spot.0) / d, (goal.1 - spot.1) / d);
        // Going towards goal, not away from it or across the pitch.
        let (vx, vy) = (self.agents[victim].vx, self.agents[victim].vy);
        let speed = vx.hypot(vy);
        if speed > 1.5 && vx * ux + vy * uy < 0.3 * speed {
            return false;
        }
        // Where he would have shot from, along his line to goal, and
        // whether that is a chance at all (a tight angle near the byline
        // is not).
        let shoot_d = DOGSO_SHOOT_AT().min(d);
        let shoot_at = (goal.0 - ux * shoot_d, goal.1 - uy * shoot_d);
        if self.chance_at(vteam, shoot_at, 0.0) < DOGSO_MIN_XG() {
            return false;
        }
        // Could anybody else have stopped him on his way there? Clean
        // through, with space ahead, a carrier goes at most of his top
        // speed (as `carry` in open space does).
        let carry = (self.max_speed(victim) * 0.85).max(3.0);
        let run = (d - shoot_d).max(0.0);
        let steps = (run / 2.0).ceil().max(1.0) as usize;
        let cover = DOGSO_COVER();
        for o in self.on_pitch(team) {
            if o == offender {
                continue;
            }
            let keeper = self.agents[o].slot.position == GK;
            for k in 0..=steps {
                let s = run * k as f32 / steps as f32;
                let at = (spot.0 + ux * s, spot.1 + uy * s);
                let t_att = s / carry;
                let t_def = self.reach_time(o, at, CONTROL_REACH());
                if keeper {
                    // A keeper standing in his goal is the one-on-one that
                    // makes it a chance; only one who would have come out
                    // and got there clearly first takes it away.
                    if dist(at, goal) > shoot_d + 2.0 && t_def + cover <= t_att {
                        return false;
                    }
                } else if t_def <= t_att + cover {
                    return false;
                }
            }
        }
        true
    }

    pub(super) fn foul(&mut self, offender: usize, victim: usize) {
        self.mark_move(victim, MoveKind::Contact, Some(offender));
        self.record_action(offender, ActionKind::Foul);
        let team = self.agents[offender].team;
        let (oid, vid) = (self.agents[offender].player.id, self.agents[victim].player.id);
        let spot = self.pos(victim);
        let victim_team = 1 - team;
        let styled = self.referee_has_style();
        let in_box = self.in_box(team, spot);
        let victim_progress = self.to_frac(victim_team, spot.0);
        let defenders_back = self
            .on_pitch(team)
            .into_iter()
            .filter(|&i| i != offender && self.agents[i].slot.position != GK && self.to_frac(victim_team, self.agents[i].x) > victim_progress)
            .count();
        let clear_dogso_zone = self.denied_clear_chance(offender, victim);
        // The referee lets play go on when the fouled side is on the attack,
        // except on a clear last-man DOGSO outside the 6-yard box where stopping
        // play for the straight red is the norm.
        let advantage = styled
            && !in_box
            && !(clear_dogso_zone && victim_progress < 0.90)
            && victim_progress > 0.55
            && self.rng.chance(f64::from(ADVANTAGE_MAX() * f32::from(self.cond.referee.advantage) / 100.0));
        // A shout for a penalty a poor referee does not give.
        let mut waved = styled && in_box && {
            let miss = PENALTY_MISS() * (60.0 - f32::from(self.cond.referee.accuracy)).max(0.0) / 60.0;
            miss > 0.0 && self.rng.chance(f64::from(miss))
        };
        let var = self.cond.referee.var;
        if waved && var > 0 && self.rng.chance(f64::from(0.55 + 0.35 * f32::from(var) / 100.0)) {
            // VAR sends him to the monitor, and he points to the spot.
            waved = false;
            self.stoppage += 60.0;
            let text = format!("VAR review: the referee goes to the monitor and gives the penalty for the foul on {}.", self.agents[victim].player.name);
            self.push_note(victim_team, NoteKind::Tactical { text });
        }
        // Cynical professional foul stopping a fast breakaway in transition.
        let dogso = !waved && !advantage && clear_dogso_zone;
        let from_behind = self.to_frac(victim_team, self.agents[offender].x) < victim_progress - 0.005;
        // Stopping a promising attack that was not an obvious chance (a
        // man still covering, too far out, going away from goal): the
        // cynical foul is a yellow wherever it is outside the box.
        let tactical_foul = !in_box && !advantage && !waved && !dogso && victim_progress > 0.45 && defenders_back <= 1;
        let mut waved = waved;
        let mut simulation_booked = false;
        if advantage {
            self.push_note(team, NoteKind::Advantage { offender: oid, victim: vid });
        } else if waved {
            let disc = self.agents[victim].player.discipline;
            let diver = (disc > 0 && disc < 45) || self.attr(victim, |a| a.flair) >= 0.78;
            if diver && self.rng.chance(0.22) {
                self.push_note(victim_team, NoteKind::Simulation { player: vid, booked: true });
                // A booking like any other: it counts in the team's stats,
                // a second one sends him off.
                self.book(victim);
                simulation_booked = true;
            } else if diver && in_box && self.rng.chance(0.08) {
                // Rare controversial dive that fools the referee into pointing to the spot!
                waved = false;
                self.push_note(victim_team, NoteKind::Simulation { player: vid, booked: false });
            } else {
                self.push_note(victim_team, NoteKind::PenaltyWaved { victim: vid });
            }
        } else if tactical_foul {
            if self.rng.chance(0.35) {
                self.push_note(team, NoteKind::ShirtPull { offender: oid, victim: vid });
            } else {
                self.push_note(team, NoteKind::TacticalFoul { offender: oid, victim: vid });
            }
        } else {
            self.push_note(team, NoteKind::Foul { offender: oid, victim: vid });
        }
        if !waved {
            self.stats[team].fouls += 1;
            self.agents[offender].stats.rating -= 0.05;
        }
        let strict = f32::from(self.cond.referee_strictness) / 100.0;
        let provoked = self.beh(victim).provoke_player == Some(oid);
        let rough = self.beh(offender).rough_up_player == Some(vid);
        let reckless = self.beh(offender).reckless_player == Some(vid);
        let booked = if self.agents[offender].yellow > 0 {
            if provoked { 0.62 } else { 0.35 }
        } else {
            1.0
        };
        let mut card_chance = (0.06 + 0.12 * strict + 0.06 * self.attr(offender, |a| a.aggression)) * booked * CARD_RATE();
        if tactical_foul {
            card_chance = card_chance.max(0.78 * booked);
        }
        if provoked {
            card_chance *= 1.45;
        }
        if rough {
            card_chance = (card_chance * 1.55).max(0.42 * booked);
        }
        if reckless {
            card_chance = card_chance.max(0.88);
        }
        if self.has(offender, PlayerTrait::ArguesWithOfficials) {
            card_chance *= 1.25;
        }
        if styled && self.cond.referee.consistency < 100 {
            // An inconsistent referee: the same tackle is a card one day and nothing the next.
            let swing = CARD_NOISE() * (1.0 - f32::from(self.cond.referee.consistency) / 100.0);
            card_chance *= (1.0 + swing * self.rng.uniform(-1.0, 1.0) as f32).max(0.0);
        }
        if waved {
            if simulation_booked {
                self.begin_restart(RestartKind::FreeKick, team, spot, None, 20.0);
                self.place_for_restart();
            }
            // Nothing given, nobody booked: play goes on.
            return;
        }
        // Extreme reckless foul or DOGSO (denying a clear goalscoring opportunity).
        if reckless && self.rng.chance(f64::from(0.32 + 0.28 * strict)) {
            self.push_note(team, NoteKind::Tactical { text: format!("HORROR TACKLE! {} lunges recklessly into {} — straight red!", self.agents[offender].player.name, self.agents[victim].player.name) });
            self.send_off(offender);
            self.stoppage += 20.0;
        } else if dogso && !in_box {
            // Last-man DOGSO outside the box is a straight red (occasional lenient miss on wide angles, VAR can upgrade).
            let ref_acc = f32::from(self.cond.referee.accuracy) / 100.0;
            let wide_edge = (self.y_frac(victim_team, spot.1) - 0.5).abs() > 0.22;
            let bottled = styled && wide_edge && ref_acc < 0.55 && self.rng.chance(0.35);
            let var_red = bottled && var > 0 && self.rng.chance(f64::from(0.55 + 0.35 * f32::from(var) / 100.0));
            if !bottled || var_red {
                let prefix = if var_red { "VAR UPGRADES TO RED! " } else { "LAST MAN! " };
                self.push_note(
                    team,
                    NoteKind::Tactical {
                        text: format!(
                            "{prefix}{} brings down {} clean through on goal — straight red for denying a clear goalscoring opportunity!",
                            self.agents[offender].player.name, self.agents[victim].player.name
                        ),
                    },
                );
                self.send_off(offender);
                self.stoppage += if var_red { 55.0 } else { 25.0 };
            } else {
                self.book(offender);
                self.stoppage += 10.0;
            }
        } else if dogso && in_box {
            // IFAB double-jeopardy rule inside the penalty area: cynical pull-back /
            // foul from behind with no play on the ball is still a straight red;
            // a genuine attempt on the ball is downgraded to a yellow + penalty.
            let cynical = from_behind || rough || self.rng.chance(0.28);
            if cynical {
                self.push_note(
                    team,
                    NoteKind::Tactical {
                        text: format!(
                            "PENALTY & RED CARD! {} hauls down {} denying a clear goalscoring opportunity with no attempt on the ball!",
                            self.agents[offender].player.name, self.agents[victim].player.name
                        ),
                    },
                );
                self.send_off(offender);
                self.stoppage += 25.0;
            } else {
                self.push_note(
                    team,
                    NoteKind::Tactical {
                        text: format!(
                            "Penalty and a yellow card for {} — genuine attempt to play the ball avoids a DOGSO red.",
                            self.agents[offender].player.name
                        ),
                    },
                );
                self.book(offender);
                self.stoppage += 15.0;
            }
        } else if self.rng.chance(f64::from(card_chance)) {
            self.book(offender);
            self.stoppage += 10.0;
        }
        let injure_p = if reckless { 0.048 } else if rough { 0.016 } else { 0.005 };
        self.maybe_injure(victim, injure_p);
        if advantage && self.agents[victim].on_pitch {
            return;
        }
        if in_box {
            self.pds_penalty_conceded(offender);
            self.penalty(victim_team);
            return;
        }
        if !self.agents[victim].on_pitch {
            self.begin_restart(RestartKind::FreeKick, victim_team, spot, None, 25.0);
            self.place_for_restart();
            return;
        }
        let goal = self.goal_centre(victim_team);
        let right = self.y_frac(victim_team, spot.1) > 0.5;
        let routine = self.sheets[victim_team].set_pieces.routine(RoutineKind::FreeKick, right).cloned();
        let choice = routine.as_ref().map(|r| r.choice).unwrap_or(FreeKickChoice::Auto);
        let d = dist(spot, goal);
        let frac = self.to_frac(victim_team, spot.0);
        // A big wall puts takers off going for goal.
        let wall_size = match self.sheets[team].set_pieces.wall {
            0 => 4.0,
            w => f64::from(w),
        };
        let shoot = match choice {
            FreeKickChoice::Auto => d < 28.0 && self.rng.chance(0.45 * (1.0 + 0.12 * (4.0 - wall_size))),
            FreeKickChoice::Shoot => d < 32.0,
            FreeKickChoice::Cross | FreeKickChoice::Short => false,
        };
        let best = |e: &Self, f: fn(&Attributes) -> u8| {
            e.on_pitch(victim_team).into_iter().filter(|&i| e.agents[i].slot.position != GK).max_by(|&a, &b| e.attr(a, f).total_cmp(&e.attr(b, f)))
        };
        let indirect = self.sheets[victim_team].takers.free_kicks_indirect;
        let (kind, taker, delay) = if routine.is_some() && choice == FreeKickChoice::Short && frac > 0.55 {
            // Worked short to a teammate, who plays on from a better angle.
            (RestartKind::FreeKickShort, self.designated(victim_team, indirect).or(Some(victim)), 14.0)
        } else if routine.is_some() && choice == FreeKickChoice::Cross && d < 42.0 && frac > 0.6 {
            // A free kick crossed into the box.
            (RestartKind::FreeKickCross, self.designated(victim_team, indirect).or_else(|| best(self, |a| a.crossing)).or(Some(victim)), 22.0)
        } else if shoot {
            let chosen = self.sheets[victim_team].takers.free_kick_taker(right);
            let t = self.designated(victim_team, chosen).or_else(|| best(self, |a| a.free_kick_taking)).unwrap_or(victim);
            let id = self.agents[t].player.id;
            self.push_note(victim_team, NoteKind::FreeKick { taker: id });
            (RestartKind::FreeKickShot, Some(t), 30.0)
        } else {
            (RestartKind::FreeKick, None, if frac < 0.5 { 20.0 } else { 26.0 })
        };
        self.begin_restart(kind, victim_team, spot, taker, delay);
        self.place_for_restart();
    }

    pub(super) fn penalty(&mut self, team: usize) {
        let order = self.sheets[team].takers.penalty_list();
        // An exhausted or rattled first choice hands the ball to the next in line.
        let fit = |e: &Self, i: usize| e.agents[i].fitness > 0.35 && e.agents[i].mood > -0.4;
        let listed: Vec<usize> = order.into_iter().filter_map(|id| self.designated(team, Some(id))).collect();
        let first = listed.iter().copied().find(|&i| fit(self, i)).or_else(|| listed.first().copied());
        let taker = first.or_else(|| {
            self.on_pitch(team).into_iter().filter(|&i| self.agents[i].slot.position != GK).max_by(|&a, &b| {
                (self.attr(a, |x| x.finishing) + self.attr(a, |x| x.composure)).total_cmp(&(self.attr(b, |x| x.finishing) + self.attr(b, |x| x.composure)))
            })
        });
        let Some(t) = taker else { return };
        let id = self.agents[t].player.id;
        self.push_note(team, NoteKind::Penalty { taker: id });
        let goal = self.goal_centre(team);
        let spot = (goal.0 + if team == 0 { -11.0 } else { 11.0 }, goal.1);
        self.stoppage += 30.0;
        self.begin_restart(RestartKind::Penalty, team, spot, Some(t), 45.0);
        self.place_for_restart();
    }

    // ----- movement -----------------------------------------------------------------------

    /// For a keeper and a ball running into his goal: the point of its
    /// path in his box where he can gather it with the most time to
    /// spare, and the seconds from now it gets there.
    fn safe_take(&self, k: usize) -> Option<(f32, (f32, f32))> {
        let team = self.agents[k].team;
        let lag = (self.agents[k].react_at - self.clock).max(0.0) + 0.2;
        let t0 = self.clock - self.path_at;
        // He has to get there before a forward does.
        let first_opp =
            self.on_pitch(1 - team).into_iter().map(|o| self.intercept(o, self.head_reach(o))).filter(|x| x.2).map(|x| x.0).fold(f32::INFINITY, f32::min);
        let mut best: Option<(f32, f32, (f32, f32))> = None;
        for p in self.path.iter().filter(|p| p.t >= t0) {
            if p.t - t0 > first_opp - 0.15 {
                break;
            }
            // In his box and in front of the line.
            let gx = self.own_goal_x(team);
            let front = if gx < self.length() / 2.0 { p.x > gx + 0.3 } else { p.x < gx - 0.3 };
            if !front || !self.in_box(team, (p.x, p.y)) {
                continue;
            }
            if p.z > 1.9 {
                continue;
            }
            let spare = p.t - t0 - self.reach_time(k, (p.x, p.y), 0.5) - lag;
            if spare > 0.2 && best.is_none_or(|b| spare > b.0) {
                best = Some((spare, p.t - t0, (p.x, p.y)));
            }
        }
        best.map(|b| (b.1, b.2))
    }

    /// The earliest point of the ball's path a player can get to: seconds
    /// from now, the point, and whether he gets there before the ball.
    fn intercept(&self, i: usize, max_z: f32) -> (f32, (f32, f32), bool) {
        let a = &self.agents[i];
        let lag = (a.react_at - self.clock).max(0.0) + 0.2;
        let t0 = self.clock - self.path_at;
        let (l, w) = (self.length(), self.width());
        let mut last = (self.bx.clamp(0.0, l), self.by.clamp(0.0, w));
        for p in &self.path {
            if p.t < t0 {
                continue;
            }
            if p.x < -0.5 || p.x > l + 0.5 || p.y < -0.5 || p.y > w + 0.5 {
                break;
            }
            last = (p.x, p.y);
            if p.z > max_z {
                continue;
            }
            let need = self.reach_time(i, (p.x, p.y), 0.7) + lag;
            if need <= p.t - t0 {
                return (p.t - t0, (p.x, p.y), true);
            }
        }
        (self.reach_time(i, last, 0.0) + lag, last, false)
    }

    /// Seconds `i` needs to get within `reach` of `to`, from where he is and
    /// the way he is moving. As in the movement model he has to swing his
    /// momentum round before he can run at it: a man running the wrong way
    /// has to stop first, and one already running that way is there sooner.
    pub(super) fn reach_time(&self, i: usize, to: (f32, f32), reach: f32) -> f32 {
        self.reach_time_on(i, self.legs(i), to, reach)
    }

    /// What `reach_time` needs to know of how `i` moves, for a caller who
    /// asks it about many spots: his full speed, his agility and how fast
    /// he can change his speed.
    fn legs(&self, i: usize) -> (f32, f32, f32) {
        let agile = self.move_attr(i, |x| x.agility);
        (self.max_speed(i).max(0.5) * 0.93, agile, 2.6 + 3.2 * self.move_attr(i, |x| x.acceleration) + agile)
    }

    fn reach_time_on(&self, i: usize, (vmax, agile, mut acc): (f32, f32, f32), to: (f32, f32), reach: f32) -> f32 {
        let a = &self.agents[i];
        let (dx, dy) = (to.0 - a.x, to.1 - a.y);
        let full = (dx * dx + dy * dy).sqrt();
        let d = full - reach;
        if d <= 0.0 {
            return 0.0;
        }
        let (ux, uy) = (dx / full, dy / full);
        let along = a.vx * ux + a.vy * uy;
        let cur = a.vx.hypot(a.vy);
        if cur > 1.8 {
            let align = (along / cur).clamp(-1.0, 1.0);
            if align < 0.35 {
                acc *= 1.0 - ((0.35 - align) / 1.35).clamp(0.0, 1.0) * (0.36 - 0.12 * agile);
            }
        }
        // The change of velocity he needs.
        let (cx, cy) = (vmax * ux - a.vx, vmax * uy - a.vy);
        let dv = (cx * cx + cy * cy).sqrt();
        // Swinging the velocity round to full speed at the target, while
        // the speed towards it climbs from `along` to full.
        let t1 = dv / acc;
        let s1 = 0.5 * (along + vmax) * t1;
        if s1 >= d && t1 > 1e-3 {
            let ap = ((vmax - along) / t1).max(0.1);
            return ((-along + (along * along + 2.0 * ap * d).max(0.0).sqrt()) / ap).max(0.0);
        }
        t1 + (d - s1) / vmax
    }

    /// Who goes for a free ball, and where each of them runs to.
    fn pick_chasers(&mut self) -> Vec<(usize, (f32, f32), f32)> {
        if self.clock - self.path_at > 0.8 {
            self.refresh_path();
        }
        let k = self.kick;
        let since = self.clock - k.at;
        let lofted = self.bz > HEAD_LOW() || self.bvz > 2.0;
        let mut out: Vec<(usize, (f32, f32))> = Vec::new();
        let mut best_out: [Option<(usize, f32, (f32, f32), bool)>; 2] = [None; 2];
        // Whether the ball is running out of play before anyone can get to
        // it, and the soonest each side can get to it if not.
        let (l, w) = (self.length(), self.width());
        let going_out = k.kind != KickKind::Shot && self.path.last().is_some_and(|p| p.x < -0.5 || p.x > l + 0.5 || p.y < -0.5 || p.y > w + 0.5);
        // A ball running into a goal is not going out for the side whose
        // goal it is: they have to stop it.
        let into_goal = if k.kind != KickKind::Shot { self.path_into_goal().map(|g| g.0) } else { None };
        let mut first = [f32::INFINITY; 2];
        // (idx, raw_t, intercept_pt, ok, in_box, dx_from_goal, dy_from_mid)
        let mut gk_cand: [Option<(usize, f32, (f32, f32), bool, bool, f32, f32)>; 2] = [None; 2];
        for i in 0..self.agents.len().min(22) {
            let a = &self.agents[i];
            if !a.on_pitch || a.busy > 0.4 {
                continue;
            }
            if self.restart_taker == Some(i) || (i == k.kicker && since < 0.9 && k.kind != KickKind::Touch) {
                continue;
            }
            let gk = a.slot.position == GK;
            if gk && (a.dive.is_some() || self.shot.is_some()) {
                continue;
            }
            let max_z = if lofted && !gk {
                self.head_reach(i)
            } else if gk {
                2.4
            } else {
                HEAD_LOW()
            };
            let (mut t, mut p, mut ok) = self.intercept(i, max_z);
            let team = a.team;
            if gk && into_goal == Some(team) {
                // Going in: he takes it where he is surest of it, in his
                // box, low enough to gather, with the most time to spare.
                if let Some(safe) = self.safe_take(i) {
                    (t, p, ok) = (safe.0, safe.1, true);
                }
            }
            if gk && !self.in_box(team, p) {
                // Outside his box he can't use his hands: the ball has to
                // be at his feet, or his head, like anyone else's.
                (t, p, ok) = self.intercept(i, if lofted { self.head_reach(i) } else { HEAD_LOW() });
            }
            if gk {
                // Strict GK box discipline: stay in/around the penalty area and
                // never sprint 20-26m into midfield for contested loose balls.
                let own_x = self.own_goal_x(team);
                let mid_y = self.width() / 2.0;
                let dx_g = (p.0 - own_x).abs();
                let dy_m = (p.1 - mid_y).abs();
                let sweep = self.beh(i).sweep.clamp(-0.5, 1.0);
                let in_box = dx_g <= 14.5 && dy_m <= 17.5;
                let in_sweep = sweep > 0.25 && dx_g <= (16.5 + 3.5 * sweep) && dy_m <= 19.0;
                if in_box || in_sweep {
                    gk_cand[team] = Some((i, t, p, ok, in_box, dx_g, dy_m));
                    if ok || !going_out || into_goal == Some(team) {
                        first[team] = first[team].min(t);
                    }
                }
                continue;
            }
            if ok || !going_out || into_goal == Some(team) {
                first[team] = first[team].min(t);
            }
            let rank = t + if ok { 0.0 } else { 4.0 };
            if best_out[team].is_none_or(|b| rank < b.1) {
                best_out[team] = Some((i, rank, p, ok));
            }
        }
        let mut best: [Option<(usize, f32, (f32, f32), bool)>; 2] = best_out;
        for team in 0..2 {
            if let Some((i, t, p, ok, in_box, dx_g, dy_m)) = gk_cand[team] {
                let opp_t = best_out[1 - team].map(|b| b.1).unwrap_or(99.0);
                let own_def_t = best_out[team].map(|b| b.1).unwrap_or(99.0);
                let six_yard = dx_g <= 7.0 && dy_m <= 9.8;
                // In his six-yard box his hands win a ball he gets to level
                // with a forward; further out he has to be there first. A
                // ball he can't reach, or a forward will get to first, he
                // leaves and sets himself for the header instead.
                // How sure of getting there first he must be before he
                // leaves his line: a keeper who rushes out well goes on a
                // tighter race, one who commands his area does so for a
                // ball in the air.
                let bold = if lofted { self.attr_or(i, |a| a.command_of_area, |a| a.aerial_reach) } else { self.attr_or(i, |a| a.rushing_out, |a| a.one_on_ones) } - 0.8;
                let should_come = if into_goal == Some(team) {
                    // Going in: if he can get to it, it is his.
                    ok
                } else if in_box {
                    let need = (0.35 - 0.5 * bold).clamp(0.1, 0.6);
                    ok && if six_yard { t < opp_t + 0.1 + 0.3 * bold.max(0.0) } else { t + need < opp_t && t + 0.15 < own_def_t }
                } else {
                    // Sweeper-keeper outside the box: only rush if decisively beating everyone.
                    let need = (0.70 - 0.8 * bold).clamp(0.3, 1.1);
                    ok && t + need < opp_t && t + 0.45 < own_def_t
                };
                if should_come {
                    let rank = t + if ok { 0.0 } else { 4.0 };
                    best[team] = Some((i, rank, p, ok));
                }
            }
        }
        let receiver = k.to.filter(|&m| self.agents[m].on_pitch && !k.settled);
        if let Some(m) = receiver {
            let max_z = if lofted { self.head_reach(m) } else { HEAD_LOW() };
            let (_, p, _) = self.intercept(m, max_z);
            out.push((m, p));
        }
        for (team, b) in best.iter().enumerate() {
            let Some((i, t, p, ok)) = *b else { continue };
            if out.iter().any(|x| x.0 == i) {
                continue;
            }
            if team == k.team && receiver.is_some() && !k.settled {
                // The pass is for someone: leave it to him unless it has gone
                // astray, or one of theirs will be there before him and this
                // man is nearer to it than he is.
                let astray = receiver.is_some_and(|m| {
                    let (his, _, reach) = self.intercept(m, self.head_reach(m));
                    let theirs = first[1 - team];
                    !reach || (ok && theirs < his - BEATEN_BY() && t < his && k.offside & (1 << i) == 0)
                });
                if !astray {
                    continue;
                }
            }
            let open = matches!(k.kind, KickKind::Touch | KickKind::Clear | KickKind::Shot) || since > 3.0 || self.body().speed() < 4.0;
            if team != k.team && !ok && !open {
                continue;
            }
            out.push((i, p));
        }
        // A cross: bodies attack the ball and bodies defend it, but no more
        // than two from a side go for it; the rest hold their men and zones.
        if k.kind == KickKind::Cross {
            for team in 0..2 {
                let already = out.iter().filter(|x| self.agents[x.0].team == team).count();
                let mut close: Vec<usize> = self
                    .on_pitch(team)
                    .into_iter()
                    .filter(|&i| self.agents[i].slot.position != GK && i != k.kicker && dist(self.pos(i), k.target) < 14.0 && !out.iter().any(|x| x.0 == i))
                    .collect();
                close.sort_by(|&a, &b| dist(self.pos(a), k.target).total_cmp(&dist(self.pos(b), k.target)));
                for &i in close.iter().take(MAX_CHASERS().saturating_sub(already)) {
                    let (_, p, ok) = self.intercept(i, self.head_reach(i));
                    out.push((i, if ok { p } else { k.target }));
                }
            }
        }
        if let Some(g) = self.claim.filter(|&g| self.agents[g].on_pitch && !out.iter().any(|x| x.0 == g)) {
            // He called for it, but he stays on his line once it is plain
            // that he won't get there, or that a forward will get there first.
            let (t, p, ok) = self.intercept(g, 2.6);
            let opp_t = best_out[1 - self.agents[g].team].map(|b| b.1).unwrap_or(99.0);
            if ok && t < opp_t + 0.2 {
                out.push((g, p));
            }
        }
        let crossed = k.kind == KickKind::Cross;
        out.into_iter()
            .map(|(i, p)| {
                let max = self.max_speed(i);
                let pace =
                    if crossed || self.agents[i].slot.position == GK { max } else { self.chase_pace(i, p, lofted, going_out, first[1 - self.agents[i].team]) };
                (i, p, pace)
            })
            .collect()
    }

    /// How hard a player runs for a free ball. When it is a race he goes
    /// flat out. A man who will be there well before anyone from the other
    /// side (`theirs`, the soonest they can get to it) runs only as hard as
    /// he needs to and arrives with time on the ball; if he eases off too
    /// much the race tightens, and he speeds up again. A ball running out
    /// of play that nobody can reach he follows at a run.
    fn chase_pace(&self, i: usize, p: (f32, f32), lofted: bool, going_out: bool, theirs: f32) -> f32 {
        let max = self.max_speed(i);
        let max_z = if lofted { self.head_reach(i) } else { HEAD_LOW() };
        let (t, _, ok) = self.intercept(i, max_z);
        let margin = CHASE_MARGIN();
        let floor = (JOG_SPEED() * self.graft(i)).min(max);
        let is_target = !self.kick.settled && self.kick.to == Some(i) && matches!(self.kick.kind, KickKind::Pass | KickKind::Cross);
        if going_out && is_target {
            // Intended pass receiver: spend short-burst energy to sprint and keep a wide/overhit
            // pass from rolling out for a throw-in!
            let can_boost = self.agents[i].burst > 0.08 && self.effort_mode(i) >= 0;
            if ok {
                return if can_boost { max * 1.06 } else { max };
            }
            // Even if slightly short at base speed, burst-sprint if reasonably reachable.
            let gap = dist(self.pos(i), p);
            if can_boost && gap < 16.0 {
                return max * 1.08;
            }
            return (floor * 1.5).min(max);
        }
        if !ok && going_out {
            return (floor * 1.5).min(max);
        }
        if theirs - t <= margin {
            return max;
        }
        let a = &self.agents[i];
        let lag = (a.react_at - self.clock).max(0.0) + 0.2;
        let run = (dist((a.x, a.y), p) - 0.7).max(0.0);
        let time = (theirs - margin - lag).max(0.1);
        (run / time / 0.93 * 1.1).clamp(floor, max)
    }

    pub(super) fn move_players(&mut self) {
        if self.plan_now || self.step.is_multiple_of(2) {
            self.plan_now = false;
            self.plan_moves();
        }
        self.integrate();
    }

    /// How hard a player works off the ball, 1.0 being an ordinary shift:
    /// his work rate, and the effort his manager has asked of him. Working
    /// harder means more running, and more running costs fitness.
    pub(super) fn graft(&self, i: usize) -> f32 {
        super::graft_for(self.attr(i, |a| a.work_rate), self.effort_mode(i))
    }

    /// How fast an off-ball player needs to go to his spot in the shape.
    /// Most of a match is walking and jogging: players hurry when the ball
    /// is near, when the ball has got behind them, or in the seconds after
    /// it changes hands, and otherwise jog across with the play. A side
    /// working harder jogs quicker, gets back sooner and makes more runs.
    fn shape_pace(&self, i: usize, target: (f32, f32), defending: bool, transitioning: bool) -> f32 {
        let team = self.agents[i].team;
        let max = self.max_speed(i);
        let graft = self.graft(i);
        let p = self.pos(i);
        let bp = self.ball_pos();
        let own = self.goal_centre(1 - team);
        let urgency = dist(p, target);
        // Near the ball every yard counts.
        let near = ((26.0 - dist(p, bp)) / 16.0).clamp(0.0, 1.0);
        let jog = (JOG_SPEED() * graft).min(max);
        let hurry = jog + (max * (0.72 * graft).min(0.85) - jog).max(0.0) * near;
        // The time he has to get there: a moment with the ball on top of
        // him, longer when it is far away and would have to travel to him.
        // He runs only as hard as that needs, a hard-working player a
        // little harder.
        let in_time = (SHAPE_TIME() + dist(p, bp) / SHAPE_BALL_PACE().max(1.0)) / graft.max(0.5);
        if defending {
            let def_track = self.pds_behavior(i).def_track;
            // His place is between the ball and goal but the ball has got
            // past him: a recovery run. A forward whose place is up the
            // pitch has no need to race back.
            let needed_behind = dist(target, own) < dist(bp, own) + 4.0;
            let caught_out = dist(p, own) > dist(bp, own) - 2.0;
            if needed_behind && caught_out && (urgency > 4.0 - 8.0 * (graft - 1.0) || transitioning) {
                // How hard he runs back depends on the danger and on his
                // job: with the ball near his goal, or the other side
                // breaking at it, he gets back as fast as he can; with it
                // far away a midfielder or a forward jogs back into the
                // shape. A player whose legs have gone (or who is carrying
                // a knock) may already be jogging at his top speed.
                // When it matters most it is a true sprint, and he digs into
                // his reserves for it: a man running with the ball cannot go
                // as fast as one running without it.
                let need = self.recovery_need(i, transitioning);
                let flat = ((need - RECOVER_FLAT()) / (1.0 - RECOVER_FLAT()).max(0.01)).clamp(0.0, 1.0);
                let sprint = (max * ((0.9 * graft).min(0.97) + (1.0 + RECOVER_BURST() - (0.9 * graft).min(0.97)) * flat)).max(jog);
                let top = jog + (sprint - jog) * need;
                return ((urgency * 1.4).clamp(jog, top) * def_track).min(max * (1.0 + RECOVER_BURST()));
            }
            // Sliding with the play near the ball is quick, but it is not a sprint.
            return ((urgency / in_time).max(jog.min(urgency * 0.9)).min(hurry) * def_track).min(max);
        }
        // In possession, the break after winning it is the time to go, if
        // there is a break on and he is one of those whose job is to go.
        let ahead = self.to_frac(team, p.0) > self.to_frac(team, bp.0);
        if transitioning && ahead {
            let need = self.break_need(i);
            if need > 0.0 {
                let sprint = max * (0.88 * graft).min(0.97);
                let top = jog + (sprint - jog) * need;
                return (urgency * 1.4).clamp(jog.min(urgency), top.max(hurry));
            }
        }
        // A run: the third man going beyond, a full-back going past the man
        // on the ball, or a forward attacking the
        // space on the last defender's shoulder.
        let fwd = (self.to_frac(team, target.0) - self.to_frac(team, p.0)) * self.length();
        let third_man = self.runner[team].is_some_and(|(r, until)| r == i && self.clock < until) || self.overlap.is_some_and(|(r, _)| r == i);
        let on_line = self.to_frac(team, target.0) > self.offside_line(team) - 0.04 - 0.3 * (graft - 1.0);
        if fwd > 4.0 && (third_man || (on_line && self.pass_on(i, target))) {
            let sprint = max * (0.85 * graft).min(0.95);
            return (urgency * 1.6).clamp(jog, sprint.max(jog));
        }
        (urgency / in_time).max(jog.min(urgency * 0.9)).min(hurry)
    }

    /// How much a recovery run matters, 0 (jog back) to 1 (flat out): the
    /// danger, from how near the ball is to his goal and whether the other
    /// side is breaking, times how much his job is to be behind the ball.
    fn recovery_need(&self, i: usize, transitioning: bool) -> f32 {
        let team = self.agents[i].team;
        let bd = dist(self.ball_pos(), self.goal_centre(1 - team));
        let danger = RECOVERY_DANGER();
        let near = ((danger + 25.0 - bd) / 25.0).clamp(0.0, 1.0);
        let breaking = if transitioning { 0.4 * ((danger + 50.0 - bd) / 30.0).clamp(0.0, 1.0) } else { 0.0 };
        let (job, floor) = match self.agents[i].slot.position {
            GK | CB | LB | RB | DM => (1.0, 0.35),
            CM => (0.85, 0.15),
            AM | LW | RW => (0.6, 0.0),
            ST => (0.3, 0.0),
        };
        // A role that tracks back takes the job more seriously.
        let job = job + (-4.0 * self.beh(i).defend_x).max(0.0);
        ((near + breaking).min(1.0) * job * self.graft(i)).clamp(floor, 1.0)
    }

    /// Whether a team-mate on the ball could play a pass into a run to
    /// `to`: he has it under control, nobody is on top of him, and the run
    /// is within his range. A forward times his run in behind for that
    /// moment rather than setting off while the ball is still being won.
    fn pass_on(&self, i: usize, to: (f32, f32)) -> bool {
        let Ball::Held(c) = self.ball else { return false };
        if c == i || self.agents[c].team != self.agents[i].team {
            return false;
        }
        let range = 25.0 + 20.0 * self.attr(c, |a| a.passing).max(self.attr(c, |a| a.vision));
        self.clock - self.held_at > 0.3 && self.pressure(c, 3.0) < 0.5 && dist(self.pos(c), to) < range
    }

    /// How much a player in possession just after winning the ball needs to
    /// sprint forward, 0 (he moves up into the shape) to 1 (flat out). It
    /// is a counter-attack when few of the other side are goal-side of the
    /// ball; most balls won in midfield find them still in shape behind
    /// it. The forwards break first, then the midfielders who get forward;
    /// centre-backs step up rather than sprint.
    fn break_need(&self, i: usize) -> f32 {
        let team = self.agents[i].team;
        let g = self.goal_centre(team);
        let bd = dist(self.ball_pos(), g);
        let back = self.defenders_back(team, g, bd) as f32;
        let mut on = ((BREAK_BACK() - back) / 3.0).clamp(0.0, 1.0);
        match self.instr(team).on_win {
            OnWin::Counter => on = (on + 0.25 * (0.5 + self.sheets[team].drill.transition)).min(1.0),
            OnWin::HoldShape => on *= 0.5,
            OnWin::Balanced => {}
        }
        let job = match self.agents[i].slot.position {
            ST | LW | RW | AM => 1.0,
            CM => 0.7,
            LB | RB => 0.45,
            DM => 0.3,
            GK | CB => 0.0,
        };
        let job = job + 0.3 * self.beh(i).runs;
        (on * job * self.graft(i)).clamp(0.0, 1.0)
    }

    /// Speed for staying with a man: his pace, plus enough to close the gap.
    fn follow_pace(&self, i: usize, o: usize, spot: (f32, f32), cap: f32) -> f32 {
        let theirs = self.agents[o].vx.hypot(self.agents[o].vy);
        let gap = dist(self.pos(i), spot);
        // A good marker closes the gap to his spot more keenly.
        let keen = 0.6 + 0.9 * self.attr(i, |a| a.marking);
        (theirs + keen * gap).clamp(cap.min(1.5), cap)
    }

    /// While the ball is dead nobody stands like a statue: players shift
    /// about their spot, check their shoulder and take a few steps, and in
    /// the box at a corner the attackers jostle and move to lose their
    /// markers (who go with them). A back line keeps its depth.
    fn restart_drift(&self, i: usize, t: (f32, f32)) -> (f32, f32) {
        let Some(r) = &self.restart else { return t };
        if self.sp_marks.get(i).copied().flatten().is_some() {
            return t;
        }
        let a = &self.agents[i];
        let team = a.team;
        let goal = (self.attack_goal_x(r.team), self.width() / 2.0);
        let crowded = matches!(r.kind, RestartKind::Corner | RestartKind::FreeKickCross | RestartKind::LongThrow) && dist(t, goal) < 20.0;
        let (mut rx, ry, pace) = if crowded && team == r.team {
            (RESTART_JOSTLE(), RESTART_JOSTLE() * 1.2, 0.7)
        } else if crowded {
            (0.6, 0.7, 0.6)
        } else {
            (RESTART_DRIFT() * 0.8, RESTART_DRIFT(), 0.35)
        };
        // At a free kick a defender in the line, and anyone level with it,
        // holds his depth: the line decides who is offside.
        if matches!(r.kind, RestartKind::FreeKick | RestartKind::FreeKickShort | RestartKind::FreeKickCross | RestartKind::FreeKickShot) {
            rx = rx.min(0.4);
        }
        // Each player has his own rhythm, and it is new at every restart.
        let seed = (i as f32 * 2.399 + r.ready_at * 0.131).fract() * std::f32::consts::TAU;
        let s = self.clock;
        let off = (rx * (pace * s + seed).sin(), ry * (pace * 0.83 * s + 1.7 * seed).sin());
        let mut p = (t.0 + off.0, t.1 + off.1);
        if r.kind == RestartKind::KickOff {
            // Each side stays in its own half.
            let half = self.length() / 2.0;
            let own_left = self.own_goal_x(team) < half;
            p.0 = if own_left { p.0.min(half - 0.5) } else { p.0.max(half + 0.5) };
        }
        let p = (p.0.clamp(0.5, self.length() - 0.5), p.1.clamp(0.5, self.width() - 0.5));
        self.restart_clamp(i, p)
    }

    /// While the ball is dead, players walk to their places, and only hurry
    /// if they would not otherwise get there in time.
    fn restart_pace(&self, i: usize, to: (f32, f32), cap: f32) -> f32 {
        let d = dist(self.pos(i), to);
        if d < 0.4 {
            return cap.min(1.0);
        }
        let left = self.restart.as_ref().map(|r| r.ready_at - self.clock).unwrap_or(0.0);
        let need = d / (left - 0.5).max(0.8);
        (need * 1.15).clamp(WALK_SPEED(), cap.max(WALK_SPEED()))
    }

    /// Where defender `i` stands to mark `o`: `gap` metres goal-side of
    /// him and leaning to the side the ball is on, a step ahead of where he
    /// is going. While an opponent has the ball at his feet, a defender of
    /// the back line does not follow his man back past the line it holds:
    /// a forward who goes beyond it is offside.
    pub(super) fn mark_spot(&self, i: usize, o: usize, gap: f32, cap: Option<f32>) -> (f32, f32) {
        let team = self.agents[i].team;
        let own = self.goal_centre(1 - team);
        let oa = &self.agents[o];
        // A good marker reads where his man is going, not where he is.
        // A poor one follows where the man was a moment ago and is left
        // behind when he goes.
        let ahead = (-0.35 + 0.95 * self.attr(i, |a| a.marking)).clamp(-0.15, 0.5);
        let op = (oa.x + oa.vx * ahead, oa.y + oa.vy * ahead);
        let unit = |v: (f32, f32)| {
            let n = v.0.hypot(v.1);
            if n > 0.1 {
                (v.0 / n, v.1 / n)
            } else {
                (0.0, 0.0)
            }
        };
        let g = unit((own.0 - op.0, own.1 - op.1));
        let bp = self.ball_pos();
        let to_ball = unit((bp.0 - op.0, bp.1 - op.1));
        let u = unit((0.75 * g.0 + 0.25 * to_ball.0, 0.75 * g.1 + 0.25 * to_ball.1));
        let u = if u == (0.0, 0.0) { g } else { u };
        let mut spot = (op.0 + u.0 * gap, op.1 + u.1 * gap);
        if matches!(self.agents[i].slot.position, CB | LB | RB) && matches!(self.ball, Ball::Held(_) | Ball::Dead) {
            let ball = self.to_frac(team, self.def_ref(team).0);
            // A team-mate already deeper than the line plays the forwards
            // on: then he goes with his man as far as that.
            let deepest = self.deepest_other(team, i).unwrap_or(1.0);
            let hold = (self.hold_line(ball).min((ball - 0.045).max(0.04)) - 0.5 / self.length()).min(deepest);
            if self.to_frac(team, spot.0) < hold {
                spot.0 = self.to_x(team, hold);
            }
        }
        if let Some(cap) = cap {
            if self.to_frac(team, spot.0) > cap {
                spot.0 = self.to_x(team, cap);
            }
        }
        // A midfielder in his own half stays goal-side of the ball: a man
        // behind it he screens from in front, cutting off the ball back.
        let ball = self.to_frac(team, self.def_ref(team).0);
        if !self.beh(i).outlet && self.in_midfield(i, self.agents[i].oop_slot.x, ball) {
            spot = self.goal_side(team, spot);
        }
        spot
    }

    /// Reading the play: a defender off the ball with nobody to mark leans
    /// from his spot in the shape towards the lane of the most dangerous
    /// pass near him, so that it is his to cut out. How far he leans, and
    /// how well he picks the lane, is his positioning: a poor reader stays
    /// where the shape put him.
    fn read_lane(&self, i: usize, carrier: Option<usize>, spot: (f32, f32), cover: Option<&[(usize, usize)]>) -> (f32, f32) {
        let lean_max = LANE_LEAN();
        if lean_max <= 0.0 || self.agents[i].slot.position == GK {
            return spot;
        }
        let team = self.agents[i].team;
        let Some(c) = carrier.filter(|&c| self.agents[c].team != team) else { return spot };
        let read = self.attr(i, |a| a.positioning);
        let lean = lean_max * ((read - 0.35) / 0.5).clamp(0.0, 1.0);
        if lean < 0.05 {
            return spot;
        }
        let cp = self.pos(c);
        let own = self.goal_centre(1 - team);
        let mut best: Option<(f32, (f32, f32))> = None;
        for o in self.on_pitch(1 - team) {
            if o == c || self.agents[o].slot.position == GK {
                continue;
            }
            let op = self.pos(o);
            if dist(op, spot) > 14.0 || dist(op, own) > dist(cp, own) + 12.0 {
                continue;
            }
            // The second presser only slides across to a forward outlet
            // beyond him. Leave an assigned screen to its own defender.
            if let Some(screens) = cover {
                if dist(op, own) >= dist(spot, own) || screens.iter().any(|&(_, receiver)| receiver == o) {
                    continue;
                }
            }
            // The covering player and zonal screens both read visible
            // runs. A defender still cannot leave his permitted lane.
            let op = self.read_cover_run(i, o, cp);
            let (lane, t) = segment_distance(spot, cp, op);
            if !(0.25..=0.9).contains(&t) || lane > 7.0 {
                continue;
            }
            let danger = 1.0 / (1.0 + dist(op, own) / 18.0);
            if best.is_none_or(|b| danger > b.0) {
                best = Some((danger, (cp.0 + (op.0 - cp.0) * t, cp.1 + (op.1 - cp.1) * t)));
            }
        }
        let Some((_, pt)) = best else { return spot };
        let d = dist(spot, pt);
        if d < 0.1 {
            return spot;
        }
        let m = lean.min(d) / d;
        (spot.0 + (pt.0 - spot.0) * m, spot.1 + (pt.1 - spot.1) * m)
    }

    fn isolated_on_ball(&self, c: usize) -> bool {
        let team = self.agents[c].team;
        let cp = self.pos(c);
        let line = self.offside_line(team).max(self.to_frac(team, cp.0));
        !self.agents.iter().enumerate().any(|(j, a)| {
            if j == c || !a.on_pitch || a.team != team || a.busy > 0. || self.to_frac(team, a.x) > line {
                return false;
            }
            let p = self.pos(j);
            dist(cp, p) <= PRESS_OUTLET() && !self.agents.iter().any(|o| {
                if !o.on_pitch || o.team == team || o.beaten_timer > 0. || o.busy > 0. {
                    return false;
                }
                let (gap, along) = segment_distance((o.x, o.y), cp, p);
                along > 0. && gap < PRESS_SCREEN()
            })
        })
    }

    // Read the receiving foot and pace only during the first turn.
    // A player can show his back while standing completely still.
    fn vulnerable_reception(&self, c: usize) -> bool {
        let a = &self.agents[c];
        let direction = (self.attack_goal_x(a.team) - a.x).signum();
        self.clock - self.received_at < TURN_TIME()
            && (self.received_weak || self.received_slow || direction * a.hx < -PRESS_TURNED())
    }

    /// Whether a team-mate of `i` stands between a carrier at `cp` and the
    /// goal they defend, close enough to meet him if he gets past `i`.
    fn press_covered(&self, i: usize, cp: (f32, f32)) -> bool {
        let team = self.agents[i].team;
        let own = self.goal_centre(1 - team);
        let gd = dist(cp, own).max(0.1);
        self.on_pitch(team).into_iter().any(|m| {
            let q = self.pos(m);
            let d = dist(q, cp);
            let along = ((q.0 - cp.0) * (own.0 - cp.0) + (q.1 - cp.1) * (own.1 - cp.1)) / (d.max(0.1) * gd);
            m != i && self.agents[m].slot.position != GK && self.agents[m].beaten_timer <= 0.0 && d < PRESS_CURVE_COVER() && along > PRESS_BEHIND
        })
    }

    fn press_cover(&self, i: usize, c: usize, cover_gap: f32, lanes: &[(usize, usize)]) -> (f32, f32) {
        // The cover: goal-side of the carrier, a few metres behind
        // the presser and on the inside, ready if he is beaten.
        let cp = self.pos(c);
        let own = self.goal_centre(self.agents[c].team);
        let d = dist(cp, own).max(0.1);
        let gap = cover_gap.min(d - 1.0).max(2.2);
        let inside = (self.width() / 2.0 - cp.1).clamp(-2.2, 2.2);
        let spot = (cp.0 + (own.0 - cp.0) / d * gap, cp.1 + (own.1 - cp.1) / d * gap + inside);
        // Project the lane read onto the transverse axis to keep the
        // same goal-side depth behind the first defender.
        let lane = self.read_lane(i, Some(c), spot, Some(lanes));
        let across = ((own.1 - cp.1) / d, (cp.0 - own.0) / d);
        let shift = (lane.0 - spot.0) * across.0 + (lane.1 - spot.1) * across.1;
        (spot.0 + shift * across.0, spot.1 + shift * across.1)
    }

    /// The defending side's marking picture: who picks up whom among the
    /// opponents off the ball, as (defender, attacker, gap in metres
    /// goal-side). Players already busy (closing down, going for the ball,
    /// screening a pass) and those with a marking order of their own are
    /// left out, and so are the attackers already taken.
    ///
    /// Zonal: a defender takes an opponent who is within reach of the spot
    /// he guards in the shape, and lets him go to the next man when he
    /// leaves it. Man: he takes the opponent nearest to him and to his
    /// place, from further, and goes with him. Mixed: the back line zonal,
    /// the midfield and forwards man for man. The most dangerous opponents
    /// are picked up first, and a pair holds while it still makes sense.
    fn assign_marks(&self, def: usize, carrier: Option<usize>, busy: &[usize], fixed: &[(usize, usize, f32)]) -> Vec<(usize, usize, f32, Option<f32>)> {
        let att = 1 - def;
        let instr = self.instr(def);
        let adv = &instr.advanced;
        let own_goal = self.goal_centre(att);
        let ball_frac = self.to_frac(def, self.def_ref(def).0);
        let deep = ball_frac < 0.4;
        let defenders: Vec<usize> = self
            .on_pitch(def)
            .into_iter()
            .filter(|&d| {
                let b = self.beh(d);
                self.agents[d].slot.position != GK
                    && !busy.contains(&d)
                    && !fixed.iter().any(|m| m.0 == d)
                    && !b.outlet
                    && b.def_movement != crate::tactics::DefMovement::Sweep
                    && self.mark_target(d).is_none()
            })
            .collect();
        // Marking orders by position or on the playmaker are kept for those players.
        let ordered: Vec<usize> = self.on_pitch(def).into_iter().filter(|&d| !busy.contains(&d)).filter_map(|d| self.mark_target(d)).collect();
        // Opponents far upfield of the ball are no danger yet.
        let ahead = (ball_frac + MARK_AHEAD() / self.length()).max(35.0 / self.length());
        let attackers: Vec<usize> = self
            .on_pitch(att)
            .into_iter()
            .filter(|&o| Some(o) != carrier && self.agents[o].slot.position != GK && !fixed.iter().any(|m| m.1 == o) && !ordered.contains(&o))
            .filter(|&o| self.to_frac(def, self.agents[o].x) < ahead)
            .collect();
        let mut pairs: Vec<(f32, usize, usize)> = Vec::new();
        let mut caps: Vec<Option<f32>> = vec![None; self.agents.len()];
        for &d in &defenders {
            let spot = self.shape_target(d, false);
            let dp = self.pos(d);
            let b = self.beh(d);
            let back = matches!(self.agents[d].slot.position, CB | LB | RB);
            let striker = self.agents[d].slot.position == ST;
            let man = match adv.marking {
                MarkingScheme::Zonal => false,
                MarkingScheme::Man => true,
                MarkingScheme::Mixed => !back,
            };
            if !man {
                // A zonal defender steps out of his space only so far to
                // meet a man: past that he stays goal-side, in front of it.
                caps[d] = Some(self.to_frac(def, spot.0) + ZONE_STEP() / self.length());
            }
            let mut reach = if man { MAN_REACH() } else { ZONE_REACH() };
            if deep {
                reach *= 1.3;
            }
            if b.mark_tight || instr.tight_marking {
                reach *= 1.2;
            }
            if adv.track_runners && !back {
                reach *= 1.15;
            }
            if !adv.painted.protect.is_empty() {
                let (tx, ty) = (self.to_frac(def, spot.0), self.y_frac(def, spot.1));
                if adv.painted.protect.contains(&crate::tactics::zones::cell(tx, ty)) {
                    reach *= crate::tactics::zones::PROTECT_MARK();
                }
            }
            for &o in &attackers {
                let op = self.pos(o);
                if striker && self.to_frac(def, op.0) * self.length() < FORWARD_DROP() {
                    // Deep in his own half a striker leaves the man to the
                    // midfield and stays up for the ball out.
                    continue;
                }
                let mut r = reach;
                if self.opp_order(o).is_some_and(|x| x.tight) {
                    r *= 1.2;
                }
                let from_spot = dist(op, spot);
                let mut cost = if man { 0.5 * from_spot + 0.5 * dist(op, dp) } else { from_spot };
                let had = self.marking.get(d).copied().flatten() == Some(o);
                if had {
                    // Holds on to his man a little longer than he would pick him up.
                    r *= if man { 1.5 } else { 1.25 };
                }
                if cost > r {
                    continue;
                }
                if had {
                    // And a team-mate takes him over only if clearly better placed.
                    cost -= MARK_STICK();
                }
                // Those nearest goal are picked up first.
                cost += 0.08 * dist(op, own_goal);
                pairs.push((cost, d, o));
            }
        }
        pairs.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)).then(a.2.cmp(&b.2)));
        let mut out: Vec<(usize, usize, f32, Option<f32>)> = Vec::new();
        for (_, d, o) in pairs {
            if out.iter().any(|m| m.0 == d || m.1 == o) {
                continue;
            }
            let b = self.beh(d);
            // How close he stands to his man: tight in and around the box,
            // closer for a good marker or when told to mark tightly.
            let near_goal = dist(self.pos(o), own_goal) < MARK_ZONE();
            let mut gap = if near_goal {
                0.9
            } else if deep {
                1.0
            } else {
                2.0
            };
            gap *= (1.25 - 0.5 * self.attr(d, |a| a.marking)).clamp(0.6, 1.3);
            if b.mark_tight || instr.tight_marking || self.opp_order(o).is_some_and(|x| x.tight) {
                gap *= 0.6;
            }
            match adv.marking {
                MarkingScheme::Zonal => gap *= 1.1,
                MarkingScheme::Man => gap *= 0.88,
                MarkingScheme::Mixed => {}
            }
            out.push((d, o, gap, caps[d]));
        }
        out
    }

    /// The nearest team-mates come to show for a carrier who has had the
    /// ball a while, or has a man on him: each picks a spot 9 to 17 m away
    /// where a pass to him would arrive (read as the carrier reads it), out
    /// of the presser's shadow and with nobody on top of him, not too far
    /// for him to get to. The two take different spots. Chosen afresh
    /// every `SUPPORT_LOOK` seconds.
    fn plan_support(&mut self, carrier: Option<usize>, dead: bool) {
        let Some(c) = carrier.filter(|_| !dead) else {
            self.support.clear();
            self.support_for = None;
            return;
        };
        if self.agents[c].slot.position == GK || self.guard == Some(c) {
            self.support.clear();
            self.support_for = None;
            return;
        }
        let held = self.clock - self.held_at;
        // Team-mates come to show for him once he has had it a while, or
        // straight away when a man is on him or on his way.
        let needs = held >= SUPPORT_AFTER() || (held >= 0.8 && self.pressure(c, HOLD_ROOM()) > 0.0) || (held >= 0.3 && self.to_frac(self.agents[c].team, self.pos(c).0) < 0.5 && self.arrival(c) < SUPPORT_SOON());
        if !needs {
            self.support.clear();
            self.support_for = None;
            return;
        }
        let team = self.agents[c].team;
        // Match the flag decision. A cutback behind the ball is legal
        // even after the carrier has got beyond the last defender.
        let offside = self.offside_line(team).max(self.to_frac(team, self.bx));
        if self.support_for == Some(c) && self.clock - self.support_at < SUPPORT_LOOK()
            && self.support.iter().all(|&(i, s)| self.agents[i].on_pitch && self.to_frac(team, s.0) <= offside)
        {
            return;
        }
        self.support_for = Some(c);
        self.support_at = self.clock;
        self.support.clear();
        let cp = self.pos(c);
        let (l, w) = (self.length(), self.width());
        let frac = self.to_frac(team, cp.0);
        let mut mates: Vec<(f32, usize)> = self
            .on_pitch(team)
            .into_iter()
            .filter(|&m| m != c && Some(m) != self.last_passer && self.agents[m].slot.position != GK && self.agents[m].busy <= 0.0)
            .map(|m| (dist(self.pos(m), cp), m))
            .filter(|&(d, _)| d < SUPPORT_RANGE())
            .collect();
        mates.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        let opps = self.on_pitch(1 - team);
        // Keep the pair local. A runner occupying a defender can be
        // more useful staying high than dropping into a neighbour's lane.
        let duties = self.support_duties(c, &mates);
        for (&(_, m), duty) in mates.iter().zip(duties) {
            if self.support.len() >= SUPPORT_N() {
                break;
            }
            if duty == intent::Duty::Stretch {
                continue;
            }
            let mp = self.pos(m);
            let speed = self.max_speed(m) * (0.6 + 0.2 * self.attr(m, |a| a.off_ball) + 0.1 * self.attr(m, |a| a.teamwork));
            let mut best: Option<(f32, (f32, f32))> = None;
            for r in [9.0f32, 13.0, 17.0] {
                for k in 0..12 {
                    let ang = k as f32 * std::f32::consts::TAU / 12.0;
                    let s = (cp.0 + r * ang.cos(), cp.1 + r * ang.sin());
                    if s.0 < 2.0 || s.0 > l - 2.0 || s.1 < 2.0 || s.1 > w - 2.0 {
                        continue;
                    }
                    let sf = self.to_frac(team, s.0);
                    if sf > offside && sf > 0.5 {
                        continue;
                    }
                    if !self.can_show(c, m, s, duty) {
                        continue;
                    }
                    let open = opps.iter().map(|&o| dist(self.pos(o), s)).fold(f32::MAX, f32::min);
                    if open < 3.5 || self.support.iter().any(|x| dist(x.1, s) < 8.0) {
                        continue;
                    }
                    // He has to get there in time to be of use.
                    let travel = dist(mp, s);
                    if travel / speed.max(1.0) > 3.0 {
                        continue;
                    }
                    let ps = self.pass_success(c, m, s).0;
                    let progress = (sf - frac).clamp(-0.15, 0.25);
                    let score = ps * (1.0 + 0.6 * progress) * (0.85 + 0.15 * ((open - 3.5) / 6.0).min(1.0)) - 0.01 * travel;
                    if best.is_none_or(|b| score > b.0) {
                        best = Some((score, s));
                    }
                }
            }
            if let Some((_, s)) = best {
                self.support.push((m, s));
            }
        }
    }

    /// Decides where every player wants to go and how fast.
    fn plan_moves(&mut self) {
        let carrier = match self.ball {
            Ball::Held(c) => Some(c),
            _ => None,
        };
        let dead = self.ball == Ball::Dead;
        let attacking = self.possession_team;
        let breakout = self.read_breakout(carrier);
        // Pressers: the nearest defender closes the carrier down, and a
        // second may come across to cover him. Nobody else leaves his post.
        let mut pressers: Vec<usize> = Vec::new();
        // How tight the cover sits behind the presser: more pressing, closer.
        let mut cover_gap = COVER_GAP();
        // Near goal both step in to close the carrier down; further out the
        // second holds off as cover.
        let mut cover_on = false;
        // A carrier pinned against a touchline or the byline with a man on
        // him and nowhere to go: the presser goes in, a second man comes.
        let mut pinned = false;
        // Pressers past the first two screen the carrier's nearest passing
        // options: (defender, receiver whose lane he stands in).
        let mut lanes: Vec<(usize, usize)> = Vec::new();
        if let Some(c) = carrier.filter(|&c| self.guard != Some(c)) {
            let def = 1 - self.agents[c].team;
            let pressing = f32::from(self.instr(def).pressing) / 100.0;
            let press_drill = self.sheets[def].drill.pressing;
            let press_range = (8.5 + 17.5 * pressing) * (0.85 + 0.15 * press_drill);
            // Hand the press to a team-mate while the previous defender
            // is grounded or recovering from a lost duel.
            let available = |i: usize| {
                let a = &self.agents[i];
                a.slot.position != GK && a.busy <= 0. && a.beaten_timer <= 0.
            };
            let mut by_dist: Vec<usize> = self.on_pitch(def).into_iter().filter(|&i| available(i)).collect();
            let cp = self.pos(c);
            // Zonal pressing discipline:
            // - The man already pressing keeps the job unless a team-mate is
            //   clearly better placed (PRESS_STICK), so that nobody sprints,
            //   stops and hands over every few steps.
            // - Penalize leaving one's tactical zone far behind (>15m).
            // - Protect Centre-Backs from being dragged into midfield unless the
            //   carrier is right in front of the penalty area (<= 22m).
            let own = self.goal_centre(1 - def);
            let cd = dist(cp, own);
            // A man running at goal with the ball and nobody on him: whatever
            // the pressing, the defender in front of him steps out to meet
            // him rather than let him run on into the space behind.
            let ca = &self.agents[c];
            let speed = (ca.vx * ca.vx + ca.vy * ca.vy).sqrt();
            let at_goal = (ca.vx * (own.0 - cp.0) + ca.vy * (own.1 - cp.1)) / cd.max(0.1);
            let runner = cd < ENGAGE_RUN() && speed > 4.0 && at_goal > 0.6 * speed && self.pressure(c, 4.0) < 0.3;
            let eager = |e: &Self, i: usize| {
                let ip = e.pos(i);
                let mut d = dist(ip, cp);
                let in_front = dist(ip, own) < cd - 1.0;
                if dist(ip, own) > cd + 1.0 {
                    d += 14.0;
                }
                if e.pressers.contains(&i) {
                    d -= PRESS_STICK();
                }
                if runner && in_front {
                    return d;
                }
                let home = e.shape_target(i, false);
                let zone_d = dist(cp, home);
                if zone_d > 15.0 {
                    d += (zone_d - 15.0) * 0.45;
                }
                if e.agents[i].slot.position == CB && cd > 22.0 {
                    d += 12.0;
                }
                let p = e.beh(i).press;
                if p != 0.0 {
                    d - 6.0 * p
                } else {
                    d
                }
            };
            by_dist.sort_by(|&a, &b| eager(self, a).total_cmp(&eager(self, b)));
            // Close to goal, more defenders step in whatever the pressing.
            let danger = dist(cp, self.goal_centre(self.agents[c].team)) < 24.0;
            let mut count = if danger { 2 } else { 1 + usize::from(pressing > 0.65) };
            let mut range = if danger { 26.0 } else { press_range.min(26.0) };
            if !danger {
                // Line of engagement: a low block lets the ball come to it.
                let engagement = f32::from(self.instr(def).engagement) / 100.0;
                if self.to_frac(def, cp.0) > 0.5 + engagement {
                    count = 0;
                }
                let window = self.counter_press_window(def);
                let lost_recently = self.possession_team != def && self.since_won(1 - def) < window;
                match self.instr(def).on_loss {
                    OnLoss::CounterPress if lost_recently && self.sheets[def].drill.transition >= 0.4 => {
                        count += 1;
                        range += 10.0;
                    }
                    OnLoss::Regroup if self.just_lost(def) => {
                        count = count.min(1);
                        range *= 0.6;
                    }
                    _ => {}
                }
                // Where and when to press.
                let adv = &self.instr(def).advanced;
                let carrier_team = 1 - def;
                let yf = self.y_frac(carrier_team, cp.1);
                let wide = (yf - 0.5).abs() > 0.28;
                if !adv.painted.press.is_empty() {
                    // Painted press zones, in the pressing side's own frame.
                    use crate::tactics::zones;
                    let c = zones::cell(self.to_frac(def, cp.0), self.y_frac(def, cp.1));
                    if adv.painted.press.contains(&c) {
                        count += zones::PRESS_EXTRA();
                        range += zones::PRESS_RANGE();
                    } else {
                        range *= zones::OUTSIDE_RANGE();
                    }
                } else {
                    match (adv.press_zone, wide) {
                        (PressZone::Wide, true) | (PressZone::Central, false) => {
                            count += 1;
                            range += 8.0;
                        }
                        (PressZone::Wide, false) | (PressZone::Central, true) => range *= 0.75,
                        _ => {}
                    }
                }
                // One shared opportunity, even when multiple cues coincide.
                // Respect the line of engagement, regroup orders, marking
                // assignments and press range. Don't summon a distant man.
                let regroup = self.instr(def).on_loss == OnLoss::Regroup && self.just_lost(def);
                if count > 0 && !regroup && !self.carry.hands && by_dist.first().is_some_and(|&i| dist(self.pos(i), cp) < PRESS_OUTLET())
                    && (self.vulnerable_reception(c) || self.isolated_on_ball(c))
                {
                    count += 1;
                }
                let fresh = self.clock - self.received_at;
                if adv.trigger_back_pass && self.received_back && fresh < 2.5 {
                    count += 1;
                    range += 10.0;
                }
                if adv.trigger_touchline && (cp.1 < 7.0 || cp.1 > self.width() - 7.0) {
                    count += 1;
                    range += 6.0;
                }
                if adv.trigger_sideways && self.received_sideways && fresh < 2.5 {
                    count += 1;
                    range += 8.0;
                }
                if adv.trigger_full_back && self.received_by_full_back && fresh < 2.5 {
                    count += 1;
                    range += 8.0;
                }
                if adv.trigger_poor_touch && self.heavy_touch() {
                    count += 1;
                    range += 8.0;
                }
                if adv.double_wide && wide && self.to_frac(def, cp.0) < 0.5 {
                    count += 1;
                }
                // A side working hard closes down from further away; one
                // saving its legs lets the ball come to it.
                let effort = match adv.energy_effort {
                    Amount::Less => -1.0,
                    Amount::Standard => 0.0,
                    Amount::More => 1.0,
                };
                range *= 1.0 + EFFORT_PRESS() * effort;
                count = count.min(4);
            }
            // Opposition instructions on the carrier.
            if let Some(o) = self.opp_order(c) {
                if o.press > 0 {
                    count += 1;
                    range += 10.0;
                } else if o.press < 0 {
                    count = count.saturating_sub(1);
                    range *= 0.6;
                }
            }
            {
                let (l, w) = (self.length(), self.width());
                let edge = cp.1.min(w - cp.1).min(cp.0).min(l - cp.0);
                pinned = edge < PIN_EDGE() && self.clock - self.held_at > 1.0 && self.pressure(c, HOLD_ROOM()) > 0.0 && !self.carry.hands;
            }
            if pinned {
                count = count.max(2);
                range = range.max(14.0);
            }
            if runner {
                count = count.max(1);
                range = range.max(ENGAGE_RANGE());
            }
            // A keeper can still be pressed when playing a back pass with his feet.
            if self.carry.hands {
                count = 0;
            }
            pressers = by_dist.into_iter().take(count).filter(|&i| eager(self, i) < range).collect();
            // A player told to close down this opponent always goes, ahead of the others.
            let cid = self.agents[c].player.id;
            for i in self.on_pitch(def) {
                if available(i) && self.beh(i).press_player == Some(cid) && !pressers.contains(&i) && dist(self.pos(i), cp) < 30.0 && !self.carry.hands {
                    pressers.insert(0, i);
                }
            }
            // One presser and one cover go to the ball. More pressing brings
            // the cover in tighter, and sends the rest to cut off the
            // carrier's nearest passes rather than pile onto him.
            cover_gap = (COVER_GAP() - 1.2 * count.saturating_sub(2) as f32).max(3.2);
            cover_on = (!danger || dist(cp, self.goal_centre(attacking)) > 11.0) && !pinned;
            pressers.truncate(4);
            if pressers.len() > 2 {
                let mut options: Vec<usize> = self
                    .on_pitch(1 - def)
                    .into_iter()
                    .filter(|&o| o != c && self.agents[o].slot.position != GK && dist(self.pos(o), cp) < 28.0)
                    .collect();
                options.sort_by(|&a, &b| dist(self.pos(a), cp).total_cmp(&dist(self.pos(b), cp)).then(a.cmp(&b)));
                options.truncate(4);
                for &d in &pressers[2..] {
                    let dp = self.pos(d);
                    let lane = |o: usize| {
                        let op = self.read_cover_run(d, o, cp);
                        (cp.0 + (op.0 - cp.0) * 0.6, cp.1 + (op.1 - cp.1) * 0.6)
                    };
                    let pick = options
                        .iter()
                        .copied()
                        .filter(|&o| !lanes.iter().any(|l| l.1 == o))
                        .min_by(|&a, &b| dist(dp, lane(a)).total_cmp(&dist(dp, lane(b))).then(a.cmp(&b)));
                    if let Some(o) = pick.filter(|&o| dist(dp, lane(o)) < 18.0) {
                        lanes.push((d, o));
                    }
                }
                let front: Vec<usize> = pressers[..2].to_vec();
                pressers.retain(|d| front.contains(d) || lanes.iter().any(|l| l.0 == *d));
            }
            // Deep in the carrier's own half, just after he got it, the
            // nearest other defender steps across into the pass back to
            // whoever gave it to him, ready to step onto that man if it goes:
            // with the presser on the ball, the two cannot simply play it
            // back and forth round him.
            if !pressers.is_empty() && !danger && self.to_frac(1 - def, cp.0) < 0.45 && self.clock - self.received_at < 4.0 {
                if let Some(back) = self.last_passer.filter(|&b| b != c && self.agents[b].on_pitch && self.agents[b].team != def) {
                    let bp = self.pos(back);
                    if (4.0..22.0).contains(&dist(bp, cp)) && !lanes.iter().any(|l| l.1 == back) {
                        let spot = (cp.0 + (bp.0 - cp.0) * 0.6, cp.1 + (bp.1 - cp.1) * 0.6);
                        let pick = self
                            .on_pitch(def)
                            .into_iter()
                            .filter(|&d| available(d) && !pressers.contains(&d) && self.agents[d].slot.position != CB)
                            .filter(|&d| self.beh(d).mark_player.is_none())
                            .map(|d| (dist(self.pos(d), spot), d))
                            .filter(|&(g, _)| g < 15.0)
                            .min_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
                        if let Some((_, d)) = pick {
                            lanes.push((d, back));
                        }
                    }
                }
            }
        }
        self.pressers = pressers.clone();
        self.plan_support(carrier, dead);
        let channel = carrier.filter(|&c| self.guard != Some(c) && self.agents[c].slot.position != GK && self.restart.is_none())
            .and_then(|c| self.channel_run(c, breakout || (self.just_won(attacking) && self.instr(attacking).on_win == OnWin::Counter)));
        // While a pass is on its way he carries on with the run he is on.
        self.overlap = match carrier {
            Some(c) if self.guard != Some(c) && self.agents[c].slot.position != GK && self.restart.is_none() => self.overlap_run(c),
            None if !dead => self.overlap.filter(|&(i, _)| self.agents[i].on_pitch),
            _ => None,
        };
        let chase: Vec<(usize, (f32, f32), f32)> = if self.ball == Ball::Free { self.pick_chasers() } else { Vec::new() };
        self.chasers = chase.iter().map(|c| c.0).collect();

        // Who marks whom. A manager's order to mark a man comes first, then
        // the side's marking: a zonal defender picks up whoever comes into
        // the space he guards and passes him on when he leaves it, a
        // man-marker picks a man and goes with him. Each man is picked up
        // by one defender; the rest guard their spaces.
        let mut marks: Vec<(usize, usize, f32)> = Vec::new();
        // Men picked up further from goal: the marker keeps an eye on him
        // from his place in the shape rather than chasing his every step.
        let mut loose: Vec<(usize, usize, f32)> = Vec::new();
        let mut caps: Vec<Option<f32>> = vec![None; self.agents.len()];
        if carrier.is_some() || self.ball == Ball::Free || dead {
            let def = 1 - attacking;
            let own_goal = self.goal_centre(attacking);
            let defenders: Vec<usize> = self.on_pitch(def).into_iter().filter(|&d| self.agents[d].slot.position != GK).collect();
            // Explicit manager man-marking orders take priority over zonal marking
            // and track the chosen opponent across the pitch (85m leash).
            for &d in &defenders {
                if pressers.contains(&d) || self.chasers.contains(&d) {
                    continue;
                }
                if let Some(tid) = self.beh(d).mark_player {
                    if let Some(o) = self
                        .on_pitch(attacking)
                        .into_iter()
                        .find(|&o| self.agents[o].player.id == tid && Some(o) != carrier)
                    {
                        if dist(self.pos(o), own_goal) < 85.0 && !marks.iter().any(|m| m.1 == o) {
                            let gap = if self.beh(d).mark_tight { 1.05 } else { 1.5 };
                            marks.push((d, o, gap));
                        }
                    }
                }
            }
            let busy: Vec<usize> = pressers.iter().chain(self.chasers.iter()).chain(lanes.iter().map(|l| &l.0)).copied().collect();
            for (d, o, gap, cap) in self.assign_marks(def, carrier, &busy, &marks) {
                caps[d] = cap;
                if dist(self.pos(o), own_goal) < MARK_ZONE() {
                    marks.push((d, o, gap));
                } else {
                    loose.push((d, o, gap));
                }
            }
        }
        let picked: Vec<Option<usize>> = (0..self.agents.len()).map(|i| marks.iter().chain(loose.iter()).find(|m| m.0 == i).map(|m| m.1)).collect();
        self.marking = picked;
        let mut man_marked: Vec<usize> = marks.iter().chain(loose.iter()).map(|m| m.1).collect();

        // Decide every movement from the same picture, so neither side
        // reacts to the other's newer positions.
        let mut moves: Vec<(usize, (f32, f32), f32)> = Vec::with_capacity(22);
        if dead {
            self.space_out(&mut moves);
        }
        for i in 0..self.agents.len() {
            if !self.agents[i].on_pitch || Some(i) == carrier {
                continue;
            }
            let team = self.agents[i].team;
            let max = self.max_speed(i);
            if dead {
                if moves.iter().any(|m| m.0 == i) {
                    continue;
                }
                let spot = self.spots.get(i).copied().flatten();
                let (taker, kicking) = self.restart.as_ref().map(|r| (r.taker, r.team)).unwrap_or((usize::MAX, team));
                if i == taker {
                    let to = spot.unwrap_or(self.ref_point());
                    let speed = self.restart_pace(i, to, max * 0.8);
                    moves.push((i, to, speed));
                } else if let Some(p) = spot {
                    let speed = self.restart_pace(i, p, max * 0.7);
                    moves.push((i, p, speed));
                } else {
                    let t = self.shape_target(i, team == kicking);
                    let t = self.restart_clamp(i, t);
                    let urgency = dist(self.pos(i), t);
                    let speed = self.restart_pace(i, t, (urgency * 0.6).min(max * 0.6));
                    moves.push((i, t, speed));
                }
                continue;
            }
            if let Some(&(_, p, pace)) = chase.iter().find(|c| c.0 == i) {
                moves.push((i, p, pace));
                continue;
            }
            // A player who has not yet seen where the ball went carries on.
            if self.ball == Ball::Free && self.clock < self.agents[i].react_at {
                continue;
            }
            if cover_on && pressers.len() > 1 && pressers[1] == i {
                if let Some(c) = carrier {
                    let spot = self.press_cover(i, c, cover_gap, &lanes);
                    let cover_d = dist(self.pos(i), spot);
                    let cover_spd = if cover_d > 5.0 { max * 0.82 } else { (cover_d * 1.4).clamp(max * 0.35, max * 0.72) };
                    moves.push((i, spot, cover_spd));
                    continue;
                }
            }
            if let (Some(&(_, o)), Some(c)) = (lanes.iter().find(|l| l.0 == i), carrier) {
                // Screening a pass: in the lane between the carrier and his
                // option, a step goal-side, ready to step onto the receiver.
                let cp = self.pos(c);
                let op = self.read_cover_run(i, o, cp);
                let own = self.goal_centre(1 - team);
                let mid = (cp.0 + (op.0 - cp.0) * 0.6, cp.1 + (op.1 - cp.1) * 0.6);
                let d = dist(mid, own).max(0.1);
                let spot = (mid.0 + (own.0 - mid.0) / d * 1.0, mid.1 + (own.1 - mid.1) / d * 1.0);
                let gap = dist(self.pos(i), spot);
                // Stepping across into the pass back he takes up a spot at a
                // good run; screening for a press he gets there flat out.
                let run = if Some(o) == self.last_passer { 0.72 } else { 0.8 + 0.1 * self.attr(i, |a| a.work_rate) };
                let speed = if gap > 5.0 { max * run } else { (gap * 1.4).clamp(max * 0.3, max * 0.7) };
                moves.push((i, spot, speed));
                continue;
            }
            if pressers.contains(&i) {
                if let Some(c) = carrier {
                    // Close down goal-side of the carrier, between ball and goal.
                    // Sprint to close distance (>5m), then decelerate smoothly
                    // into a controlled jockeying stance within 2-4.5m.
                    let ca = &self.agents[c];
                    let own = self.goal_centre(1 - team);
                    let goal_side = dist(self.pos(i), own) < dist((ca.x, ca.y), own) - 0.5;
                    let apart = dist(self.pos(i), (ca.x, ca.y));
                    let lead = if goal_side { 0.12 } else { (apart / max.max(1.0) + 0.25).min(1.1) };
                    let cp = (ca.x + ca.vx * lead, ca.y + ca.vy * lead);
                    let d = dist(cp, own).max(0.1);
                    // He jockeys at arm's length and goes in when the moment
                    // comes (see `challenges`); near goal he gets tighter to
                    // stop the shot.
                    let hold = if pinned {
                        PIN_GAP()
                    } else if d < 22.0 {
                        CONTAIN() * 0.75
                    } else {
                        CONTAIN()
                    };
                    let gap = if goal_side { (apart - JOCKEY()).clamp(hold, 5.5).min(d - 0.5).max(0.35) } else { 1.2 };
                    // Smart defenders angle slightly inside to shepherd the carrier toward the touchline.
                    let mid_y = self.width() / 2.0;
                    let smart_def = self.attr(i, |a| a.positioning) >= 0.68 && self.attr(i, |a| a.decisions) >= 0.65;
                    let shepherd_y = if goal_side && smart_def && (cp.1 - mid_y).abs() > 8.0 {
                        if cp.1 > mid_y { -0.75 } else { 0.75 }
                    } else {
                        0.0
                    };
                    // The angle goes across the line to goal, never along
                    // it: along it, on the byline, it would hold him off
                    // the man for good.
                    let (ux, uy) = ((own.0 - cp.0) / d, (own.1 - cp.1) / d);
                    let (mut nx, mut ny) = (-uy, ux);
                    if ny * shepherd_y < 0.0 || (ny.abs() < 0.2 && (self.length() / 2.0 - cp.0) * nx < 0.0) {
                        (nx, ny) = (-nx, -ny);
                    }
                    let mut side = shepherd_y.abs();
                    if pinned && pressers.get(1) == Some(&i) {
                        // The second man comes round the other side.
                        side = -1.2;
                    }
                    let mut spot =
                        ((cp.0 + ux * gap + nx * side).clamp(0.5, self.length() - 0.5), (cp.1 + uy * gap + ny * side).clamp(1.0, self.width() - 1.0));
                    // Out of danger, in the carrier's own half, the first
                    // presser curves his run to stand in the way of the
                    // pass straight back to whoever just gave it to him,
                    // so the two cannot simply play it back and forth
                    // round him. A cleverer player leans further into it.
                    let deep = self.to_frac(ca.team, cp.0) < 0.5;
                    if deep && pressers.first() == Some(&i) {
                        if let Some(back) = self.last_passer.filter(|&b| b != c && self.agents[b].team == ca.team && self.agents[b].on_pitch) {
                            let bp = self.pos(back);
                            let bd = dist(bp, cp);
                            if (4.0..20.0).contains(&bd) {
                                // Turn round the carrier from the goal-side
                                // line towards the return pass, by no more
                                // than 35 degrees: still between him and goal.
                                let r = dist(spot, cp).max(0.35);
                                let to_goal = (spot.1 - cp.1).atan2(spot.0 - cp.0);
                                let to_back = (bp.1 - cp.1).atan2(bp.0 - cp.0);
                                let mut turn = to_back - to_goal;
                                while turn > std::f32::consts::PI {
                                    turn -= 2.0 * std::f32::consts::PI;
                                }
                                while turn < -std::f32::consts::PI {
                                    turn += 2.0 * std::f32::consts::PI;
                                }
                                let wt = 0.5 + 0.5 * self.attr(i, |a| a.decisions);
                                // Deep in the carrier's own third a run
                                // upfield matters less than the ball back:
                                // he comes round as far as level with him
                                // to stand in a square pass back. A pass
                                // further back is the next man's to cover
                                // (going round behind he would only leave
                                // the carrier the run upfield). He goes that
                                // far only with a team-mate behind him:
                                // level with the man he leaves the way to
                                // goal open, and somebody has to be in it.
                                let covered = if self.press_covered(i, cp) { 1.0 } else { 0.0 };
                                let deep_w = covered * ((0.45 - self.to_frac(ca.team, cp.0)) / 0.25).clamp(0.0, 1.0);
                                let cap = 0.61 + deep_w * (std::f32::consts::FRAC_PI_2 - 0.61);
                                let ang = to_goal + turn.clamp(-cap, cap) * wt;
                                spot = ((cp.0 + ang.cos() * r).clamp(0.5, self.length() - 0.5), (cp.1 + ang.sin() * r).clamp(1.0, self.width() - 1.0));
                            }
                        }
                    }
                    if goal_side
                        && smart_def
                        && apart < 3.6
                        && (cp.1 < 7.0 || cp.1 > self.width() - 7.0)
                        && self.clock - self.last_flavour_note >= 12.0
                        && self.rng.chance(0.012)
                    {
                        let (did, cid) = (self.agents[i].player.id, ca.player.id);
                        self.push_note(team, NoteKind::Shepherding { defender: did, attacker: cid });
                        self.last_flavour_note = self.clock;
                    }
                    let drill = 0.85 + 0.15 * self.sheets[team].drill.pressing;
                    let push = 1.0 + 0.25 * EFFORT_PRESS() * f32::from(self.effort_mode(i));
                    let base = (max * (0.84 + 0.14 * self.attr(i, |a| a.work_rate)) * drill * push).min(max);
                    // He jockeys only once he is in the way: goal-side but off
                    // to one side of the man, he first gets across into the
                    // line between him and the goal, at full speed.
                    let cpos = self.pos(c);
                    let (vx, vy) = (self.pos(i).0 - cpos.0, self.pos(i).1 - cpos.1);
                    let (gx, gy) = (own.0 - cpos.0, own.1 - cpos.1);
                    let in_line = (vx * gx + vy * gy) / (apart.max(0.1) * dist(cpos, own).max(0.1)) > IN_LINE();
                    let speed = if goal_side && apart < 5.0 && in_line {
                        let jockey_scale = 0.46 + 0.44 * ((apart - 1.5).max(0.0) / 3.5).min(1.0);
                        base * jockey_scale
                    } else {
                        base
                    };
                    moves.push((i, spot, speed));
                    continue;
                }
            }
            let defending = team != attacking;
            if let Some(&(_, o, gap)) = marks.iter().find(|m| m.0 == i) {
                let spot = self.mark_spot(i, o, gap, caps[i]);
                let speed = self.follow_pace(i, o, spot, max * 0.95);
                moves.push((i, spot, speed));
                continue;
            }
            // A man-marking job from the player's instructions. Never pile onto
            // the ball carrier (already pressed) or double-mark an attacker
            // already picked up by a teammate.
            if defending && !pressers.contains(&i) {
                if let Some(o) = self.mark_target(i) {
                    if Some(o) != carrier && !man_marked.contains(&o) {
                        let op = self.pos(o);
                        let own = self.goal_centre(1 - team);
                        let leash = if self.beh(i).mark_player.is_some() { 85.0 } else { 45.0 };
                        if dist(op, own) < leash {
                            man_marked.push(o);
                            let d = dist(op, own).max(0.1);
                            let shadow = self.beh(i).mark_player.is_none() && self.beh(i).mark_position.is_none();
                            let gap = if shadow {
                                2.5
                            } else if self.beh(i).mark_tight {
                                1.1
                            } else {
                                1.7
                            };
                            let spot = (op.0 + (own.0 - op.0) / d * gap, op.1 + (own.1 - op.1) / d * gap);
                            let speed = self.follow_pace(i, o, spot, max * 0.9);
                            moves.push((i, spot, speed));
                            continue;
                        }
                    }
                }
            }
            let mut target = match loose.iter().find(|m| m.0 == i) {
                Some(&(_, o, gap)) => self.mark_spot(i, o, gap, caps[i]),
                None => {
                    let t = self.shape_target(i, !defending);
                    if defending { self.read_lane(i, carrier, t, None) } else { t }
                }
            };
            let mut showing = false;
            // In possession, players ordered to Provoke or Isolate an opponent drift
            // subtly toward that opponent's flank to seek direct 1v1 duels.
            if !defending {
                if let Some(tid) = self.beh(i).provoke_player.or(self.beh(i).isolate_player) {
                    if let Some(o) = self.on_pitch(1 - team).into_iter().find(|&o| self.agents[o].player.id == tid) {
                        let op = self.pos(o);
                        target.1 = (target.1 * 0.55 + op.1 * 0.45).clamp(2.0, self.width() - 2.0);
                    }
                }
                // Off-ball passing-lane support: if an opponent sits inside the
                // passing lane between the ball carrier and this nearby teammate
                // (cover shadow), step 3.2m laterally out of the shadow to create
                // a clean passing triangle!
                if self.agents[i].slot.position != GK {
                    if let Some(c) = carrier.filter(|&c| self.agents[c].team == team) {
                        let cp = self.pos(c);
                        let lane_len = dist(cp, target);
                        if (8.0..=26.0).contains(&lane_len) {
                            let mut worst: Option<(f32, (f32, f32))> = None;
                            for o in self.on_pitch(1 - team) {
                                if self.agents[o].slot.position == GK {
                                    continue;
                                }
                                let op = self.pos(o);
                                let (sd, along) = segment_distance(op, cp, target);
                                if along > 0.15 && along < 0.92 && sd < 2.2 {
                                    if worst.is_none_or(|w| sd < w.0) {
                                        worst = Some((sd, op));
                                    }
                                }
                            }
                            if let Some((_, bp)) = worst {
                                let (l, w) = (self.length(), self.width());
                                let ux = (target.0 - cp.0) / lane_len;
                                let uy = (target.1 - cp.1) / lane_len;
                                let (nx, ny) = (-uy, ux);
                                let side_dot = (bp.0 - cp.0) * nx + (bp.1 - cp.1) * ny;
                                let step_dir = if side_dot.abs() > 0.05 {
                                    if side_dot > 0.0 { -1.0 } else { 1.0 }
                                } else {
                                    // Exact collinearity tie-break: step toward pitch centre (mirror-symmetric).
                                    let to_mid_y = w * 0.5 - target.1;
                                    if to_mid_y * ny >= 0.0 { 1.0 } else { -1.0 }
                                };
                                target.0 = (target.0 + nx * step_dir * 3.2).clamp(2.5, l - 2.5);
                                target.1 = (target.1 + ny * step_dir * 3.2).clamp(2.5, w - 2.5);
                                showing = true;
                            }
                        }
                    }
                }
            }
            // In the box, a forward with a man tight on him steps off his
            // shoulder into the space beside him, so he is free when the
            // ball comes in. A better mover gets further away.
            if !defending && self.agents[i].slot.position != GK {
                if let Some(c) = carrier.filter(|&c| c != i && self.agents[c].team == team) {
                    let goal = self.goal_centre(team);
                    let me = self.pos(i);
                    if dist(me, goal) < 18.0 && dist(self.pos(c), goal) < 35.0 {
                        let tight = self
                            .on_pitch(1 - team)
                            .into_iter()
                            .filter(|&o| self.agents[o].slot.position != GK)
                            .map(|o| (o, dist(self.pos(o), me)))
                            .filter(|&(_, d)| d < 2.0)
                            .min_by(|a, b| a.1.total_cmp(&b.1).then(a.0.cmp(&b.0)));
                        if let Some((o, _)) = tight {
                            let op = self.pos(o);
                            let away = if (me.1 - op.1).abs() > 0.1 { (me.1 - op.1).signum() } else { (self.pos(c).1 - me.1).signum() };
                            let shake = BOX_SHAKE() * (0.5 + 0.5 * self.attr(i, |a| a.off_ball));
                            let half = 20.0;
                            let mid = self.width() / 2.0;
                            target = (target.0, (me.1 + self.double_move(i, o, away, shake)).clamp(mid - half, mid + half));
                        }
                    }
                }
            }
            // Showing for a team-mate who needs help with the ball.
            if !defending {
                if let Some(&(_, spot)) = self.support.iter().find(|x| x.0 == i) {
                    target = spot;
                    showing = true;
                } else if let Some((_, spot)) = channel.filter(|&(r, _)| r == i) {
                    target = spot;
                    showing = true;
                } else if let Some((_, spot)) = self.overlap.filter(|&(r, _)| r == i) {
                    target = spot;
                }
            }
            let urgency = dist(self.pos(i), target);
            let effort = self.effort_mode(i);
            let transitioning = breakout || (!defending && self.just_won(team)) || (defending && self.just_lost(team));
            // A keeper with the ball near his goal sets himself with a few
            // quick steps, not a jog across.
            let keeper_set = self.agents[i].slot.position == GK && dist(self.ball_pos(), self.goal_centre(1 - team)) < 35.0;
            let cruise = (energy::SPRINT_SPEED() - 0.15).max(2.5);
            let mut speed = if effort > 0 && urgency > 5.5 {
                max * 0.94
            } else if urgency > 8.0 {
                if defending || transitioning {
                    max * 0.88
                } else {
                    max * 0.82
                }
            } else if defending && keeper_set {
                (urgency * KEEPER_SET()).min(max * 0.85)
            } else if defending {
                (urgency * 1.6).min(max * 0.85)
            } else if showing {
                (urgency * 1.25).min(max * 0.72)
            } else {
                (urgency * 0.9).min(max * 0.6)
            };
            if !(defending && keeper_set) {
                let pace = self.shape_pace(i, target, defending, transitioning);
                // A flat-out recovery run is faster than any run into shape.
                speed = if defending && pace > speed { pace } else { speed.min(pace) };
            }
            // Automatic & touchline energy conservation during routine off-ball repositioning:
            // let players cruise in the refill zone so they enter decisive moments with energy.
            let cap = energy_cap(self.agents[i].fitness);
            let low_burst = self.agents[i].burst < cap * 0.42;
            if effort < 0 && !(defending && urgency > 14.0) {
                speed = speed.min(cruise);
            } else if effort == 0 && !transitioning {
                if !defending && low_burst {
                    speed = speed.min(cruise);
                } else if defending && urgency <= 10.0 && self.agents[i].burst <= 0.04 {
                    speed = speed.min(cruise);
                }
            }
            moves.push((i, target, speed));
        }

        // Open-play personal-space separation: keep teammates from overlapping
        // into blobs and prevent non-tackling players from stacking on top of
        // each other, while leaving the active ball presser, ball chasers and
        // goalkeepers completely unperturbed.
        if !dead && moves.len() > 1 {
            let (l, w) = (self.length(), self.width());
            let primary_presser = pressers.first().copied();
            let is_locked = |idx: usize| -> bool {
                self.agents[idx].slot.position == GK
                    || primary_presser == Some(idx)
                    || chase.iter().any(|c| c.0 == idx)
            };
            for _ in 0..2 {
                for a in 0..moves.len() {
                    for b in (a + 1)..moves.len() {
                        let (ia, ib) = (moves[a].0, moves[b].0);
                        let lock_a = is_locked(ia);
                        let lock_b = is_locked(ib);
                        if lock_a && lock_b {
                            continue;
                        }
                        let same_team = self.agents[ia].team == self.agents[ib].team;
                        let min_sep = if same_team { 1.65 } else { 0.95 };
                        let dx = moves[b].1 .0 - moves[a].1 .0;
                        let dy = moves[b].1 .1 - moves[a].1 .1;
                        let d = (dx * dx + dy * dy).sqrt();
                        if d < min_sep {
                            let (nx, ny) = if d > 0.01 {
                                (dx / d, dy / d)
                            } else {
                                let ang = ((ia * 7 + ib * 13) % 16) as f32 * (std::f32::consts::TAU / 16.0);
                                (ang.cos(), ang.sin())
                            };
                            let push = min_sep - d;
                            if !lock_a && !lock_b {
                                moves[a].1 .0 = (moves[a].1 .0 - nx * push * 0.5).clamp(1.2, l - 1.2);
                                moves[a].1 .1 = (moves[a].1 .1 - ny * push * 0.5).clamp(1.2, w - 1.2);
                                moves[b].1 .0 = (moves[b].1 .0 + nx * push * 0.5).clamp(1.2, l - 1.2);
                                moves[b].1 .1 = (moves[b].1 .1 + ny * push * 0.5).clamp(1.2, w - 1.2);
                            } else if !lock_a {
                                moves[a].1 .0 = (moves[a].1 .0 - nx * push).clamp(1.2, l - 1.2);
                                moves[a].1 .1 = (moves[a].1 .1 - ny * push).clamp(1.2, w - 1.2);
                            } else {
                                moves[b].1 .0 = (moves[b].1 .0 + nx * push).clamp(1.2, l - 1.2);
                                moves[b].1 .1 = (moves[b].1 .1 + ny * push).clamp(1.2, w - 1.2);
                            }
                        }
                    }
                }
            }
        }

        let sprint_thr = energy::SPRINT_SPEED();
        let cruise_cap = (sprint_thr - 0.15).max(2.5);
        for (i, target, mut speed) in moves {
            let effort = self.effort_mode(i);
            let max = self.max_speed(i);
            let urgent = chase.iter().any(|c| c.0 == i)
                || pressers.contains(&i)
                || marks.iter().any(|m| m.0 == i)
                || (!dead && self.agents[i].team != attacking && dist(self.pos(i), target) > 10.0)
                || (!dead && self.agents[i].team == attacking && (breakout || self.just_won(attacking)));
            if effort > 0 && urgent && !dead {
                speed = (speed * 1.08).min(max);
            } else if effort < 0 && !dead && self.agents[i].burst < 0.06 {
                // Conserving players never overdraft: cap at jog/refill speed once energy is low.
                speed = speed.min(cruise_cap);
            }
            let wants = !dead
                && effort >= 0
                && (speed > sprint_thr * 0.94 || (urgent && speed >= max * 0.84 && dist(self.pos(i), target) > 2.2));
            let a = &mut self.agents[i];
            a.tx = target.0;
            a.ty = target.1;
            a.tspeed = speed;
            a.want_burst = wants;
        }
    }

    /// Where everyone stands for a restart, with team-mates kept a stride
    /// apart so they do not bunch on one spot: the zones, the man-markers
    /// and the players pushed back the full distance all spread out. The
    /// wall and the taker stay where they are.
    fn space_out(&self, moves: &mut Vec<(usize, (f32, f32), f32)>) {
        let (taker, kicking) = self.restart.as_ref().map(|r| (r.taker, r.team)).unwrap_or((usize::MAX, usize::MAX));
        let mut at: Vec<(usize, (f32, f32), bool)> = Vec::with_capacity(22);
        for i in 0..self.agents.len() {
            if !self.agents[i].on_pitch {
                continue;
            }
            let team = self.agents[i].team;
            let man = self.sp_marks.get(i).copied().flatten().filter(|&o| self.agents[o].on_pitch);
            let t = match (self.spots.get(i).copied().flatten(), man) {
                // A man-marker at a corner goes where his man goes, goal-side.
                (Some(_), Some(m)) => {
                    let o = self.pos(m);
                    let goal = (self.own_goal_x(team), self.width() / 2.0);
                    let d = dist(o, goal).max(0.1);
                    (o.0 + (goal.0 - o.0) / d * 0.9, o.1 + (goal.1 - o.1) / d * 0.9)
                }
                (Some(p), None) => p,
                (None, _) if i == taker => self.ref_point(),
                (None, _) => match self.marking.get(i).copied().flatten() {
                    // A marker stands tight on a man near his goal and a
                    // couple of yards off one further out.
                    Some(o) if team != kicking => {
                        let near = dist(self.pos(o), self.goal_centre(kicking)) < MARK_ZONE();
                        let gap = if near { 1.0 } else { 2.0 } * (1.25 - 0.5 * self.attr(i, |a| a.marking)).clamp(0.6, 1.3);
                        self.restart_clamp(i, self.mark_spot(i, o, gap, None))
                    }
                    _ => self.restart_clamp(i, self.shape_target(i, team == kicking)),
                },
            };
            let fixed = i == taker || self.wall.contains(&i) || self.agents[i].slot.position == GK;
            at.push((i, t, fixed));
        }
        let (l, w) = (self.length(), self.width());
        for _ in 0..6 {
            let mut moved = false;
            for a in 0..at.len() {
                for b in a + 1..at.len() {
                    let (i, j) = (at[a].0, at[b].0);
                    if self.agents[i].team != self.agents[j].team || (at[a].2 && at[b].2) {
                        continue;
                    }
                    let (pa, pb) = (at[a].1, at[b].1);
                    let d = dist(pa, pb);
                    if d >= RESTART_GAP() {
                        continue;
                    }
                    // Push apart along the line between them (or sideways if on one spot).
                    let (ux, uy) = if d > 0.05 { ((pb.0 - pa.0) / d, (pb.1 - pa.1) / d) } else { (0.0, if (i + j) % 2 == 0 { 1.0 } else { -1.0 }) };
                    let need = RESTART_GAP() - d;
                    let (sa, sb) = match (at[a].2, at[b].2) {
                        (true, _) => (0.0, need),
                        (_, true) => (need, 0.0),
                        _ => (need / 2.0, need / 2.0),
                    };
                    at[a].1 = (pa.0 - ux * sa, pa.1 - uy * sa);
                    at[b].1 = (pb.0 + ux * sb, pb.1 + uy * sb);
                    moved = true;
                }
            }
            for x in at.iter_mut() {
                x.1 = (x.1 .0.clamp(0.5, l - 0.5), x.1 .1.clamp(0.5, w - 0.5));
                if !x.2 {
                    x.1 = self.restart_clamp(x.0, x.1);
                }
            }
            if !moved {
                break;
            }
        }
        let party = self.celebration.filter(|c| self.clock < c.until);
        for (i, t, fixed) in at {
            if let Some(m) = party.and_then(|c| self.celebrating(c, i)) {
                moves.push(m);
                continue;
            }
            let t = if fixed { t } else { self.restart_drift(i, t) };
            let max = self.max_speed(i);
            let mut speed = if i == taker {
                max * 0.8
            } else if self.spots.get(i).copied().flatten().is_some() {
                max * 0.7
            } else {
                (dist(self.pos(i), t) * 0.6).min(max * 0.6)
            };
            speed = self.restart_pace(i, t, speed);
            moves.push((i, t, speed));
        }
    }

    /// Moves everyone a tick towards where they want to be: they speed up,
    /// slow down and turn as bodies do.
    pub(super) fn integrate(&mut self) {
        // Decisions, tactics and fatigue remain on the 100 ms clock.
        #[cfg(not(test))]
        let steps = MOVEMENT_STEPS;
        #[cfg(test)]
        let steps = self.movement_steps;
        let dt = DT / steps as f32;
        let decay = 0.7_f32.powf(1.0 / steps as f32);
        for step in 0..steps {
            self.integrate_step(self.clock + step as f32 * dt, dt, decay);
            if let Ball::Held(i) = self.ball {
                self.roll_control(i, dt, step as f32 * dt);
            }
            if self.record && steps == MOVEMENT_STEPS && step + 1 < steps {
                self.record_position(step as usize);
            }
        }
    }

    fn record_position(&mut self, sample: usize) {
        let cm = |v: f32| (v * 100.0).round() as i16;
        let ball = self.flight_samples.get(sample).copied().flatten().unwrap_or_else(|| self.contact_position());
        self.fine.extend(ball);
        for a in self.agents.iter().take(22) {
            self.fine.extend(if a.on_pitch || self.clock < a.exit_until { [cm(a.x), cm(a.y)] } else { [-1, -1] });
        }
    }

    fn integrate_step(&mut self, now: f32, dt: f32, busy_decay: f32) {
        let (l, w) = (self.length(), self.width());
        for i in 0..self.agents.len() {
            if !self.agents[i].on_pitch {
                // Walking off.
                let a = &mut self.agents[i];
                if now < a.exit_until {
                    let (dx, dy) = (a.exit_to.0 - a.x, a.exit_to.1 - a.y);
                    let d = (dx * dx + dy * dy).sqrt();
                    let sp = 1.4f32.min(d / dt);
                    if d > 0.05 {
                        a.vx = dx / d * sp;
                        a.vy = dy / d * sp;
                        a.x += a.vx * dt;
                        a.y += a.vy * dt;
                    }
                }
                continue;
            }
            let max = self.max_speed(i);
            let quick = self.move_attr(i, |a| a.acceleration);
            let agile = self.move_attr(i, |a| a.agility);
            let dive_phys = self.energy_phys_mult(i);
            // On a slow receiving step he can pivot towards the chosen
            // exit before his velocity defines the heading. Use the same
            // half-turn speed that a teammate budgets for an onward ball.
            let pivot = if self.ball == Ball::Held(i) && self.guard != Some(i) && !self.carry.hands {
                Some(std::f32::consts::PI * dt / self.turn_to_play(i, -1.).max(dt))
            } else {
                None
            };
            let a = &mut self.agents[i];
            if let Some(to) = a.dive {
                if now > a.dive_until {
                    a.dive = None;
                    a.busy = if matches!(a.save_style, Save::Set | Save::Step) { 0.12 } else { 0.88 - 0.38 * agile };
                    a.recover_at = now + a.busy;
                } else if now >= a.dive_at {
                    // A dive: one burst, no steering.
                    let (dx, dy) = (to.0 - a.x, to.1 - a.y);
                    if self.record && now - dt < a.dive_at {
                        let mut m = Move::new(self.step / FRAME_EVERY, i, MoveKind::Dive);
                        m.save = Some(a.save_style);
                        m.early_ms = Some(((self.clock + DT - now) * 1000.).clamp(0., 99.) as u8);
                        m.direction = Some(bearing(dx, dy));
                        self.moves.push(m);
                    }
                    let d = (dx * dx + dy * dy).sqrt();
                    let sp = match a.save_style {
                        Save::Step => KEEPER_STEP(),
                        Save::Set => 1.4,
                        Save::Spread => 2.2,
                        _ => DIVE_SPEED(),
                    } * (0.8 + 0.4 * agile)
                        * dive_phys;
                    if d > 0.05 {
                        let step = (sp * dt).min(d);
                        a.x += dx / d * step;
                        a.y += dy / d * step;
                        a.vx = dx / d * step / dt;
                        a.vy = dy / d * step / dt;
                    } else {
                        a.vx = 0.0;
                        a.vy = 0.0;
                    }
                    continue;
                }
            }
            if a.busy > 0.0 {
                a.busy -= dt;
                a.vx *= busy_decay;
                a.vy *= busy_decay;
            } else {
                let (dx, dy) = (a.tx - a.x, a.ty - a.y);
                let d = (dx * dx + dy * dy).sqrt();
                let cap_spd = if a.burst > 0.08 && a.tspeed > max { max * 1.08 } else { max };
                // How fast he can change his speed. He starts pulling up in
                // time to stop at his spot, no later than his legs allow.
                let rate = 2.6 + 3.2 * quick + agile;
                let brake = if self.ball == Ball::Held(i) { BRAKING } else { rate };
                let want = a.tspeed.min(cap_spd).min((2.0 * brake * d).sqrt());
                let (wx, wy) = if d > 0.05 { (dx / d * want, dy / d * want) } else { (0.0, 0.0) };
                let (ax, ay) = (wx - a.vx, wy - a.vy);
                let da = (ax * ax + ay * ay).sqrt();
                let cur_s = (a.vx * a.vx + a.vy * a.vy).sqrt();
                let turn_factor = if cur_s > 1.8 && want > 0.8 {
                    let align = ((a.vx * wx + a.vy * wy) / (cur_s * want)).clamp(-1.0, 1.0);
                    if align < 0.35 {
                        // Planting a foot to brake or cut sharply arcs smoothly based on agility.
                        let t = ((0.35 - align) / 1.35).clamp(0.0, 1.0);
                        1.0 - t * (0.36 - 0.12 * agile)
                    } else {
                        1.0
                    }
                } else {
                    1.0
                };
                let lim = rate * turn_factor * dt;
                if da > lim {
                    a.vx += ax / da * lim;
                    a.vy += ay / da * lim;
                } else {
                    a.vx = wx;
                    a.vy = wy;
                }
            }
            a.x = (a.x + a.vx * dt).clamp(-1.5, l + 1.5);
            a.y = (a.y + a.vy * dt).clamp(-1.5, w + 1.5);
            let s = (a.vx * a.vx + a.vy * a.vy).sqrt();
            if a.slot.position == GK && a.team != self.possession_team && s < 4.5 {
                let (dx, dy) = (self.bx - a.x, self.by - a.y);
                let d = dx.hypot(dy);
                if d > 0.05 {
                    a.hx = dx / d;
                    a.hy = dy / d;
                }
            } else if s > 0.8 {
                a.hx = a.vx / s;
                a.hy = a.vy / s;
            } else if let Some(limit) = pivot {
                let (dx, dy) = (a.tx - a.x, a.ty - a.y);
                if a.busy <= 0. && a.tspeed > 0. && dx.hypot(dy) > FOOT_ROOM() {
                    let angle = (a.hx * dy - a.hy * dx).atan2(a.hx * dx + a.hy * dy);
                    let (sin, cos) = angle.clamp(-limit, limit).sin_cos();
                    (a.hx, a.hy) = (cos * a.hx - sin * a.hy, sin * a.hx + cos * a.hy);
                }
            }
            a.run += s * dt;
        }
        // Two players cannot stand on the same spot.
        let n = self.agents.len().min(22);
        for i in 0..n {
            for j in (i + 1)..n {
                if !self.agents[i].on_pitch || !self.agents[j].on_pitch {
                    continue;
                }
                let (dx, dy) = (self.agents[j].x - self.agents[i].x, self.agents[j].y - self.agents[i].y);
                let d2 = dx * dx + dy * dy;
                if d2 < 0.36 && d2 > 1e-6 {
                    let d = d2.sqrt();
                    let push = 0.5 * (0.6 - d) / d;
                    self.agents[i].x -= dx * push;
                    self.agents[i].y -= dy * push;
                    self.agents[j].x += dx * push;
                    self.agents[j].y += dy * push;
                }
            }
        }
    }

    // ----- the tick ---------------------------------------------------------------------------

    pub(super) fn tick(&mut self) {
        self.flight_samples = [None; 2];
        self.scan_pitch();
        self.resolve_pending();
        if let (Some(t), Ball::Held(c)) = (self.taint, self.ball) {
            // The defending side has it: the attack is over, and an
            // assistant who held his flag puts it up now.
            if t.held && self.agents[c].team != t.team && self.restart.is_none() {
                self.drop_ball();
                self.call_offside(t.team, t.player, t.spot, t.line_x, t.pass_frame);
            }
        }
        self.refresh_phases();
        if TRACE.load(std::sync::atomic::Ordering::Relaxed) && self.step.is_multiple_of(5) && self.clock < 1500.0 && std::env::var("FSW_TICKS").is_ok() {
            let state = match self.ball {
                Ball::Held(c) => format!("held by {} (team {} {:?}) timer {:.1}", c, self.agents[c].team, self.agents[c].slot.position, self.decision_timer),
                Ball::Free => format!("free {:?} by {} speed {:.1} z {:.1}", self.kick.kind, self.kick.kicker, self.body().speed3(), self.bz),
                Ball::Dead => format!("dead {:?}", self.restart.as_ref().map(|r| (r.kind, r.team, r.taker, r.ready_at - self.clock))),
            };
            let near: Vec<String> = match self.ball {
                Ball::Held(c) => {
                    let mut v: Vec<(usize, f32)> = self.on_pitch(1 - self.agents[c].team).into_iter().map(|o| (o, dist(self.pos(o), self.pos(c)))).collect();
                    v.sort_by(|a, b| a.1.total_cmp(&b.1));
                    v.iter()
                        .take(4)
                        .map(|&(o, d)| {
                            let a = &self.agents[o];
                            format!(
                                "{o}:{d:.1}@({:.0},{:.0})->({:.0},{:.0}){}{}",
                                a.x,
                                a.y,
                                a.tx,
                                a.ty,
                                if a.beaten_timer > 0.0 { "b" } else { "" },
                                if a.busy > 0.0 { "z" } else { "" }
                            )
                        })
                        .collect()
                }
                _ => vec![],
            };
            eprintln!("{:>6.1}s {}-{} ball ({:.0},{:.0}) {} {:?}", self.clock, self.goals[0], self.goals[1], self.bx, self.by, state, near);
        }
        count(match self.ball {
            Ball::Dead => 10,
            Ball::Free => 11,
            Ball::Held(_) => 12,
        });
        match self.ball {
            Ball::Dead => self.dead_ball_step(),
            Ball::Free => {
                self.fly();
                self.flight_ms = None;
                if self.ball == Ball::Free {
                    self.guard_goal();
                }
                if self.ball == Ball::Free && matches!(self.kick.kind, KickKind::Pass | KickKind::Cross) && !self.kick.settled {
                    self.possession_time[self.kick.team] += DT;
                }
            }
            Ball::Held(_) => {}
        }
        if let Ball::Held(c) = self.ball {
            let team = self.agents[c].team;
            self.possession_time[team] += DT;
            let third = ((self.to_frac(team, self.agents[c].x) * 3.0) as usize).min(2);
            self.an.teams[team].zones[third] += DT;
            self.an.tick((self.clock / 60.0) as usize, team, third == 2, DT);
            self.carrier_step(c);
        }
        if let Ball::Held(c) = self.ball {
            self.challenges(c);
        }
        self.move_players();
        self.drain_energy();
        if self.step.is_multiple_of(5 * HZ) {
            self.substitutions();
        }
        if self.step.is_multiple_of(60 * HZ) {
            self.run_plans();
            self.ai_tactics();
            self.bench_shouts();
        }
        if self.step.is_multiple_of(2 * HZ) {
            self.sample_positions();
        }
        if self.record && self.step.is_multiple_of(FRAME_EVERY) {
            self.record_frame();
        }
        self.step += 1;
        self.clock += DT;
        self.period_clock += DT;
        for a in &mut self.agents {
            a.beaten_timer = (a.beaten_timer - DT).max(0.0);
            a.tackle_cd = (a.tackle_cd - DT).max(0.0);
        }
    }

    fn contact_position(&self) -> [i16; 3] {
        [self.bx, self.by, self.bz].map(|v| (v * 100.0).round() as i16)
    }

    fn mark_move(&mut self, i: usize, kind: MoveKind, opponent: Option<usize>) {
        if !self.record || i >= 22 {
            return;
        }
        let mut m = Move::new(self.step / FRAME_EVERY, i, kind);
        m.early_ms = self.flight_ms;
        m.opponent = opponent.map(|o| o as u8);
        if matches!(kind, MoveKind::KeeperTouch | MoveKind::Control | MoveKind::Header | MoveKind::Touch) {
            m.contact = Some(self.contact_position());
        }
        if kind == MoveKind::Header {
            m.surface = Some(Surface::Head);
        }
        if matches!(kind, MoveKind::Header | MoveKind::Jump) {
            // The engine resolves the aerial duel at contact. Convert the
            // contact height into the lift required above standing height.
            m.jump = Some((100.0 * self.bz - f32::from(self.agents[i].player.height_cm)).clamp(0.0, 100.0).round() as u8);
        }
        self.moves.push(m);
    }

    fn mark_kick(&mut self, i: usize, velocity: (f32, f32, f32), kind: KickKind) {
        if !self.record {
            return;
        }
        let frame = self.step / FRAME_EVERY;
        // A header can launch a pass, shot or clearance, never a second foot strike.
        if self.moves.last().is_some_and(|m| m.frame == frame && m.slot as usize == i && m.kind == MoveKind::Header) {
            return;
        }
        let action = match kind {
            _ if self.throw => MoveKind::Throw,
            KickKind::Pass => MoveKind::Pass,
            KickKind::Cross => MoveKind::Cross,
            KickKind::Shot => MoveKind::Shot,
            KickKind::Clear => MoveKind::Clear,
            KickKind::Touch => MoveKind::Touch,
        };
        let mut m = Move::new(frame, i, action);
        m.early_ms = self.flight_ms;
        m.contact = Some(self.contact_position());
        m.direction = Some(bearing(velocity.0, velocity.1));
        m.speed = Some(velocity.0.hypot(velocity.1).hypot(velocity.2).round() as u8);
        if !matches!(action, MoveKind::Throw | MoveKind::Touch) {
            let p = &self.agents[i].player;
            let stronger_left = p.left_foot > p.right_foot;
            // The foot drawn for the kick (`strike_foot`), else his better one.
            m.left = Some(self.strike_left.take().unwrap_or(stronger_left));
            let a = &self.agents[i];
            let foot = if m.left == Some(true) { -1. } else { 1. };
            let speed = velocity.0.hypot(velocity.1);
            m.surface = Some(if (a.hx * velocity.1 - a.hy * velocity.0) * foot > 0.72 * speed && a.hx * velocity.0 + a.hy * velocity.1 > 0. {
                Surface::Outside
            } else if speed > 20. {
                Surface::Instep
            } else {
                Surface::Inside
            });
        }
        self.moves.push(m);
    }

    fn record_frame(&mut self) {
        #[cfg(test)]
        let record_fine = self.movement_steps == MOVEMENT_STEPS;
        #[cfg(not(test))]
        let record_fine = true;
        if record_fine {
            self.record_position(2);
        }
        let dm = |v: f32| (v * 10.0).round().clamp(-32000.0, 32000.0) as i16;
        let state = match self.ball {
            Ball::Held(slot) => ((slot + 1) as u8) << 3,
            Ball::Free => 1,
            Ball::Dead => 2,
        };
        let sample_condition = self.ball_state.len().is_multiple_of(presentation::CONDITION_INTERVAL);
        self.ball_state.push(state | ((self.possession_team.min(1) as u8) << 2));
        self.frames.push(dm(self.bx));
        self.frames.push(dm(self.by));
        self.frames.push(dm(self.bz));
        for a in self.agents.iter().take(22) {
            let velocity = |v: f32| (v * 10.0).round() as i8 as u8;
            self.motion.extend([bearing(a.hx, a.hy), velocity(a.vx), velocity(a.vy)]);
            if sample_condition {
                let percent = |v: f32| (v.clamp(0.0, 1.0) * 100.0).round() as u8;
                let reserve = percent(a.burst / energy_cap(a.fitness).max(0.001));
                self.condition.extend([percent(a.fitness), reserve | ((a.overdrafting as u8) << 7)]);
            }
            if a.on_pitch || self.clock < a.exit_until {
                self.frames.push(dm(a.x));
                self.frames.push(dm(a.y));
            } else {
                self.frames.push(-1);
                self.frames.push(-1);
            }
        }
    }
}

#[cfg(test)]
mod flight_tests {
    use super::*;

    #[test]
    fn flight_sweeps_and_aligned_steps() {
        assert_eq!(flight_steps(0., false), 6);
        assert_eq!(flight_steps(10., true), 12);
        for speed in 0..100 {
            let steps = flight_steps(speed as f32, false);
            assert_eq!(steps % 3, 0);
            assert!((6..=24).contains(&steps));
        }
        assert_eq!(swept_distance((-1., 0.5), (1., 0.5)), 0.5);
        assert_eq!(swept_distance((1., 0.), (2., 0.)), 1.);
        assert_eq!(swept_distance((0., 0.), (0., 0.)), 0.);
    }
}

#[cfg(test)]
mod contact_tests {
    use super::super::tests::{conditions, with_bench};
    use super::*;
    fn setup() -> Engine {
        let mut e = Engine::new(with_bench(1), with_bench(2), conditions(11), true);
        e.restart = None;
        let a = &mut e.agents[9];
        a.x = 35.;
        a.y = 20.;
        a.tx = 60.;
        a.ty = 20.;
        a.hx = 1.;
        a.hy = 0.;
        e.bx = 35.;
        e.by = 20.;
        e
    }
    #[test]
    fn cover_screens_an_open_forward_lane_without_giving_up_depth() {
        let mut e = setup();
        for a in &mut e.agents[..11] {
            (a.x, a.y) = (10., 34.);
        }
        (e.agents[9].x, e.agents[9].y) = (50., 34.);
        (e.agents[7].x, e.agents[7].y) = (62., 39.);
        let open = e.press_cover(20, 9, 6., &[]);
        assert_eq!(open.0, 56.);
        assert!(open.1 > 34. && open.1 < 39.);
        let screened = e.press_cover(20, 9, 6., &[(21, 7)]);
        assert_eq!(screened, (56., 34.));
        e.agents[7].x = 50.;
        assert_eq!(e.press_cover(20, 9, 6., &[]), screened);
    }

    #[test]
    fn possession_and_recoveries_cannot_inherit_a_press_trigger() {
        let mut e = setup();
        e.clock = 25.;
        e.possession_team = 0;
        e.ball = Ball::Free;
        e.kick.team = 0;
        e.kick.kicker = 7;
        e.kick.kind = KickKind::Pass;
        e.kick.from = (47., 20.);
        e.kick.to = Some(9);
        e.kick.target = (35., 20.);
        e.kick.at = 24.;
        e.kick.air = 0;
        e.kick.settled = false;
        e.agents[9].player.left_foot = 30;
        e.agents[9].player.right_foot = 85;
        e.bvy = 3.;
        e.give_ball(9);
        assert!(e.received_back && e.received_weak && e.received_slow);
        assert!(e.vulnerable_reception(9));
        e.received_weak = false;
        assert!(e.vulnerable_reception(9));
        e.received_slow = false;
        assert!(!e.vulnerable_reception(9));
        e.agents[9].hx = -1.;
        assert!(e.vulnerable_reception(9));
        e.clock += 0.4;
        e.give_ball(20);
        assert!(!e.received_back && !e.vulnerable_reception(20));
        e.received_sideways = true;
        e.received_at = e.clock;
        e.give_ball(21);
        assert!(!e.received_sideways && !e.received_at.is_finite());
    }

    #[test]
    fn isolation_depends_on_an_available_lane() {
        let mut e = setup();
        for i in 0..22 {
            if i != 9 { (e.agents[i].x, e.agents[i].y) = (90., 40.); }
        }
        assert!(e.isolated_on_ball(9));
        (e.agents[7].x, e.agents[7].y) = (35., 30.);
        assert!(!e.isolated_on_ball(9));
        (e.agents[20].x, e.agents[20].y) = (35., 25.);
        assert!(e.isolated_on_ball(9));
        e.agents[20].beaten_timer = 0.5;
        assert!(!e.isolated_on_ball(9));
    }

    #[test]
    fn a_cutback_outlet_behind_the_ball_survives_a_high_defensive_line() {
        let mut e = setup();
        e.clock = 30.;
        e.held_at = 25.;
        e.guard = None;
        e.possession_team = 0;
        e.ball = Ball::Held(9);
        (e.bx, e.by) = (94., 34.);
        for a in &mut e.agents[..11] { (a.x, a.y) = (20., 20.); }
        for a in &mut e.agents[11..22] { (a.x, a.y) = (65., 5.); }
        (e.agents[11].x, e.agents[11].y) = (103., 34.);
        (e.agents[9].x, e.agents[9].y) = (94., 34.);
        (e.agents[7].x, e.agents[7].y) = (85., 34.);
        e.plan_support(Some(9), false);
        assert!(e.support.iter().any(|&(i, s)| i == 7 && s.0 > 65. && s.0 <= 94.));
        e.bx = 80.;
        e.agents[9].x = 80.;
        e.plan_support(Some(9), false);
        assert!(e.support.iter().all(|&(_, s)| s.0 <= 80.));
    }

    #[test]
    fn arrival_budget_uses_the_actual_type_of_pass() {
        let mut e = setup();
        e.throw = false;
        for a in &mut e.agents[11..22] { (a.x, a.y) = (90., 5.); }
        let target = (50., 20.);
        let from = (35., 20.);
        (e.agents[12].x, e.agents[12].y) = (50., 30.);
        let t = e.pass_time(0, from, target, false);
        assert_eq!(t, e.ground_time(0, 15.));
        assert!(t > 15. / PASS_PACE());
        assert_eq!(e.receive_drift(0, target, t).1, 0.);
        assert!(!e.pass_lofted(0, (70., 20.), from, true));
        assert!(e.pass_lofted(0, (70., 20.), from, false));
        assert!(e.pass_lofted(0, from, (70., 20.), false));
        (e.agents[12].x, e.agents[12].y) = (42., 20.);
        assert!(e.pass_lofted(0, from, target, false));
        assert_eq!(e.pass_time(0, from, target, false), 15. / PASS_PACE());
    }

    #[test]
    fn a_ball_in_the_air_is_read_by_who_gets_there_and_when() {
        let mut e = setup();
        for a in &mut e.agents[..22] {
            (a.x, a.y, a.vx, a.vy) = (5., 5., 0., 0.);
        }
        let (from, target) = ((35., 34.), (70., 34.));
        (e.agents[7].x, e.agents[7].y) = target;
        let free = e.air_ball(7, from, target, 0.2);
        assert!(free.clean > 0.45, "{free:?}");
        // A defender under it with him: rarely clean, but often still theirs.
        (e.agents[14].x, e.agents[14].y) = (71., 34.);
        let marked = e.air_ball(7, from, target, 0.2);
        assert!(marked.clean < 0.4 * free.clean, "{marked:?}");
        assert_eq!(marked.rival, Some(14));
        assert!(marked.second > 0.35 && marked.second < 0.5, "{marked:?}");
        // A keeper who gets there with him takes some of both.
        (e.agents[14].x, e.agents[14].y) = (5., 5.);
        let k = e.keeper(1).unwrap();
        (e.agents[k].x, e.agents[k].y) = (72., 34.);
        let swept = e.air_ball(7, from, target, 0.2);
        assert!(swept.clean < 0.6 * free.clean && swept.second < marked.second, "{swept:?}");
        // One that runs straight out is hardly worth a second ball.
        (e.agents[k].x, e.agents[k].y) = (5., 5.);
        (e.agents[7].x, e.agents[7].y) = (70., 66.);
        let wide = e.air_ball(7, (70., 31.), (70., 66.), 0.2);
        assert!(wide.clean < free.clean && wide.second < 0.6 * marked.second, "{wide:?}");
    }

    #[test]
    fn a_passer_sees_that_his_runner_is_offside() {
        let mut e = setup();
        for a in &mut e.agents[11..22] {
            a.x = 70.;
        }
        let line = e.offside_line(0);
        let mut at = |x: f32| {
            e.agents[7].x = x;
            e.onside_read(7, line)
        };
        assert!(at(68.) > 0.95);
        assert!((at(70.) - 0.5).abs() < 0.01);
        assert!(at(72.) < 0.05);
    }

    #[test]
    fn a_runner_takes_the_ball_in_his_stride_before_he_has_chosen() {
        let mut e = setup();
        for a in &mut e.agents[11..22] {
            (a.x, a.y) = (10., 5.);
        }
        e.agents[9].vx = 6.;
        let on = e.settle_spot(9, 1.).unwrap();
        assert!(on.0 - 35. > 5., "{on:?}");
        e.guard = None;
        e.possession_team = 0;
        e.ball = Ball::Held(9);
        e.clock = 30.;
        e.held_at = 30.;
        e.decision_timer = 1.;
        e.dribble_target = None;
        e.settle_to = Some(on);
        e.carrier_step(9);
        assert!(e.dribble_target.is_none());
        assert!(e.agents[9].tspeed >= 5.9, "{}", e.agents[9].tspeed);
        // Going slowly he does not speed up before he has chosen.
        e.agents[9].vx = 1.;
        assert!(e.settle_spot(9, 1.).unwrap().0 - 35. < 2.);
        e.carrier_step(9);
        assert!(e.agents[9].tspeed < 5.9, "{}", e.agents[9].tspeed);
    }

    #[test]
    fn a_first_touch_goes_into_space_and_away_from_a_man() {
        let mut e = setup();
        for a in &mut e.agents[11..22] {
            (a.x, a.y) = (100., 60.);
        }
        // Coming short with nobody near him he takes it round upfield.
        e.agents[9].vx = -2.;
        let free = e.settle_spot(9, 1.).unwrap();
        assert!(free.0 > 35., "{free:?}");
        // A man tight upfield of him: not into that man.
        (e.agents[14].x, e.agents[14].y) = (38., 20.);
        let tight = e.settle_spot(9, 1.).unwrap();
        assert!(dist(tight, (38., 20.)) > dist((35., 20.), (38., 20.)), "{tight:?}");
    }

    #[test]
    fn the_presser_goes_round_only_with_cover_behind_him() {
        let mut e = setup();
        for a in &mut e.agents[11..22] {
            (a.x, a.y) = (10., 60.);
        }
        (e.agents[20].x, e.agents[20].y) = (37., 20.);
        // Side 1 defends the goal the carrier attacks.
        assert!(!e.press_covered(20, (35., 20.)));
        let (own, d) = (e.goal_centre(0), dist((35., 20.), e.goal_centre(0)));
        let at = |m: f32| (35. + (own.0 - 35.) / d * m, 20. + (own.1 - 20.) / d * m);
        (e.agents[14].x, e.agents[14].y) = at(8.);
        assert!(e.press_covered(20, (35., 20.)));
        (e.agents[14].x, e.agents[14].y) = at(-8.);
        assert!(!e.press_covered(20, (35., 20.)));
        (e.agents[14].x, e.agents[14].y) = at(20.);
        assert!(!e.press_covered(20, (35., 20.)));
    }

    #[test]
    fn a_tackler_counts_cover_on_the_way_to_the_goal_he_defends() {
        // How well he has to read the duel before he goes in, with a
        // team-mate at `cover`.
        let needs = |cover: (f32, f32)| {
            (0..80)
                .map(|k| k as f32 * 0.02 - 0.8)
                .find(|&err| {
                    let mut e = setup();
                    for a in &mut e.agents[11..22] {
                        (a.x, a.y) = (10., 60.);
                    }
                    e.ball = Ball::Held(9);
                    e.possession_team = 0;
                    (e.agents[20].x, e.agents[20].y) = (36.4, 20.2);
                    (e.agents[14].x, e.agents[14].y) = cover;
                    e.agents[20].engage = Some(9);
                    e.agents[20].engage_err = err;
                    e.agents[20].engage_at = e.clock;
                    e.challenges(9);
                    e.agents[20].tackle_cd > 0.
                })
                .unwrap()
        };
        assert!(needs((41., 21.)) < needs((31., 19.)));
    }

    #[test]
    fn a_defender_pulls_up_at_his_spot() {
        let mut e = setup();
        for a in &mut e.agents {
            (a.x, a.y, a.vx, a.vy) = (5., 60., 0., 0.);
        }
        let a = &mut e.agents[14];
        (a.x, a.y, a.vx, a.vy, a.busy) = (60., 20., 7., 0., 0.);
        (a.tx, a.ty, a.tspeed) = (68., 20., 7.);
        let mut furthest = 0.0f32;
        for _ in 0..30 {
            e.integrate();
            furthest = furthest.max(e.agents[14].x);
        }
        assert!((e.agents[14].x - 68.).abs() < 0.3, "{}", e.agents[14].x);
        assert!(furthest < 68.4, "he ran past it to {furthest}");
    }

    #[test]
    fn a_run_with_the_ball_does_not_slow_down_before_he_looks_again() {
        let mut e = setup();
        for a in &mut e.agents {
            (a.x, a.y, a.vx, a.vy) = (5., 60., 0., 0.);
        }
        e.ball = Ball::Held(9);
        e.guard = None;
        let v = e.max_speed(9) * 0.8;
        (e.agents[9].x, e.agents[9].y, e.agents[9].vx, e.agents[9].busy) = (50., 20., v, 0.);
        let to = e.run_on(9, (57., 20.), 1.2);
        (e.agents[9].tx, e.agents[9].ty, e.agents[9].tspeed) = (to.0, to.1, v);
        for _ in 0..12 {
            e.integrate();
        }
        assert!(e.agents[9].vx > 0.95 * v, "{} of {v}", e.agents[9].vx);
        // He does not plan to run off the pitch.
        (e.agents[9].x, e.agents[9].y) = (e.length() - 4., 20.);
        let to = e.run_on(9, (e.length() - 1.5, 20.), 1.2);
        assert!((to.0 - (e.length() - 1.5)).abs() < 0.01 && to.1 == 20., "{to:?}");
    }

    #[test]
    fn a_ball_shown_to_a_defender_is_easier_to_poke_than_one_behind_the_body() {
        let mut e = setup();
        (e.agents[20].x, e.agents[20].y) = (36.3, 20.);
        let shown = e.poke_odds(20, 9, 0.2, 0.8);
        let hidden = e.poke_odds(20, 9, 0.2, 1.45);
        assert!(shown > hidden + 0.2, "{shown} {hidden}");
    }

    #[test]
    fn a_defender_goes_in_sooner_in_front_of_his_goal_than_at_halfway() {
        // How well he has to read the duel before he does anything, with the
        // ball at the man's feet and on his side.
        let needs = |x: f32| {
            (0..120)
                .map(|k| k as f32 * 0.02 - 1.2)
                .find(|&err| {
                    let mut e = setup();
                    for a in &mut e.agents[11..22] {
                        (a.x, a.y) = (10., 60.);
                    }
                    (e.agents[9].x, e.agents[9].y) = (x, 34.);
                    (e.agents[9].tx, e.agents[9].ty) = (x + 5., 34.);
                    (e.bx, e.by) = (x + 0.4, 34.);
                    e.ball = Ball::Held(9);
                    e.guard = None;
                    e.possession_team = 0;
                    (e.agents[20].x, e.agents[20].y) = (x + 1.3, 34.);
                    e.agents[20].engage = Some(9);
                    e.agents[20].engage_err = err;
                    e.agents[20].engage_at = e.clock;
                    e.challenges(9);
                    e.agents[20].tackle_cd > 0.
                })
                .unwrap()
        };
        assert!(needs(95.) < needs(52.) - 0.1);
    }

    #[test]
    fn a_nearer_team_mate_goes_when_the_receiver_will_be_beaten_to_it() {
        // A pass rolling along y = 20 for player 9 at the far end, with 7
        // beside its way. `them` is an opponent's place.
        let goes = |them: (f32, f32)| {
            let mut e = setup();
            e.guard = None;
            for a in &mut e.agents {
                (a.x, a.y, a.vx, a.vy, a.react_at) = (5., 60., 0., 0., 0.);
            }
            (e.agents[9].x, e.agents[9].y) = (70., 20.);
            (e.agents[7].x, e.agents[7].y) = (52., 24.);
            (e.agents[14].x, e.agents[14].y) = them;
            (e.agents[6].x, e.agents[6].y) = (35., 20.);
            e.possession_team = 0;
            e.launch(6, (9., 0., 0.), KickKind::Pass, Some(9), (70., 20.));
            e.kick.offside = 0;
            e.clock += 0.3;
            e.refresh_path();
            e.pick_chasers().iter().any(|c| c.0 == 7)
        };
        assert!(!goes((5., 60.)), "nobody near: it is the receiver's ball");
        assert!(goes((55., 14.)), "one of theirs gets there first");
    }

    #[test]
    fn hand_off_the_press_and_respect_keeper_possession() {
        let mut e = setup();
        for a in &mut e.agents[11..22] {
            (a.x, a.y) = (95., 34.);
        }
        for i in [20, 21] {
            (e.agents[i].x, e.agents[i].y) = (36. + (i - 20) as f32 * 5., 20.);
        }
        e.sheets[1].instructions.engagement = 100;
        e.sheets[1].instructions.pressing = 95;
        e.give_ball(9);
        e.plan_moves();
        assert_eq!(e.pressers, [20, 21]);
        e.agents[20].beaten_timer = 0.7;
        e.plan_moves();
        assert_eq!(e.pressers, [21]);
        e.agents[20].beaten_timer = 0.;
        e.agents[20].busy = 0.4;
        e.plan_moves();
        assert_eq!(e.pressers, [21]);
        e.give_ball(0);
        e.carry.hands = true;
        e.plan_moves();
        assert!(e.pressers.is_empty());
    }

    /// A heavy first touch towards an opponent: at the next touch he is as
    /// close to it as the carrier, so it is a loose ball.
    #[test]
    fn heavy_touch_can_escape() {
        let mut e = setup();
        let o = (11..22).find(|&o| e.agents[o].slot.position != GK).unwrap();
        e.agents[o].x = 36.6;
        e.agents[o].y = 20.;
        e.give_ball(9);
        e.touch_loose = 1.;
        for _ in 0..15 {
            e.roll_control(9, DT / 3., 0.);
            if e.ball == Ball::Free {
                break;
            }
        }
        assert!(e.moves.iter().any(|m| m.control == Some(Control::Heavy)));
        assert_eq!(e.ball, Ball::Free);
    }

    /// The same heavy touch with nobody near: he stretches for it, runs
    /// onto it and plays it again.
    #[test]
    fn uncontested_long_touch_is_chased_not_lost() {
        let mut e = setup();
        for o in 11..22 {
            e.agents[o].x = 90.;
        }
        e.give_ball(9);
        e.touch_loose = 1.;
        let mut chased = false;
        for _ in 0..30 {
            if let Some((x, y, _)) = e.chasing_touch(9) {
                chased = true;
                // Move him a step towards his ball, as `carrier_step` and
                // `integrate_step` would.
                let a = &mut e.agents[9];
                let (dx, dy) = (x - a.x, y - a.y);
                let d = dx.hypot(dy).max(0.01);
                let step = (7. * DT / 3.).min(d);
                a.x += dx / d * step;
                a.y += dy / d * step;
            }
            e.roll_control(9, DT / 3., 0.);
        }
        assert!(chased);
        assert_eq!(e.ball, Ball::Held(9));
        assert!(e.moves.iter().any(|m| m.control == Some(Control::Heavy)));
        assert!(e.moves.iter().any(|m| m.kind == MoveKind::Carry && m.control == Some(Control::Close)));
        assert!(dist(e.pos(9), e.ball_pos()) <= TOUCH_REACH());
        // Once he has caught and stopped it, another kick needs a step.
        let caught = e.moves.len();
        e.agents[9].vx = 2.;
        // Walk through the remaining gap and on for several strides.
        for _ in 0..45 {
            e.agents[9].x += 2. * DT / 3.;
            e.roll_control(9, DT / 3., 0.);
        }
        assert_eq!(e.ball, Ball::Held(9));
        assert!(e.moves[caught..].iter().any(|m| m.kind == MoveKind::Carry && m.speed.unwrap_or(0) > 0));
        assert!(e.bvx > 0.);
    }
    #[test]
    fn recovery_limits_second_save() {
        let mut e = setup();
        let k = e.keeper(0).unwrap();
        e.agents[k].x = 2.;
        e.agents[k].y = e.width() * 0.5;
        e.bx = 12.;
        e.by = e.width() * 0.5;
        e.bvx = -22.;
        e.refresh_path();
        e.recover_keeper(k, true);
        e.keeper_reacts(0, false);
        assert!(e.agents[k].dive_at >= e.agents[k].recover_at);
    }
    #[test]
    fn net_takes_off_centre_impact_and_returns_ball() {
        let mut e = setup();
        let mut b = BallBody::at(0., e.width() * 0.5 + 1.2, 1.6);
        b.vx = -23.;
        e.start_net(b);
        e.net_step();
        e.net_step();
        let [x, y, z] = e.moves.iter().find(|m| m.kind == MoveKind::Net).unwrap().contact.unwrap();
        assert!(x < 0 && y as f32 > e.width() * 50. && z > 0 && e.bvx > 0.);
    }
    #[test]
    fn recording_does_not_steer_play() {
        let mut a = setup();
        let mut b = setup();
        b.record = false;
        a.kickoff(0);
        b.kickoff(0);
        for _ in 0..2400 {
            a.tick();
            b.tick();
            assert_eq!(a.ball, b.ball);
            assert_eq!(a.body(), b.body());
        }
        assert!(a.moves.iter().any(|m| m.kind == MoveKind::Carry));
        assert!(b.moves.is_empty());
    }

    #[test]
    fn box_foul_with_injured_victim_leaving_pitch_still_awards_penalty() {
        let mut awarded = false;
        for seed in 1..=200u64 {
            let mut e = Engine::new(with_bench(1), with_bench(2), conditions(seed), false);
            e.restart = None;
            e.subs_used[0] = MAX_SUBS();
            // Place victim (home ST, index 10) inside away box and offender (away CB, index 12) nearby.
            (e.agents[10].x, e.agents[10].y) = (96.0, 34.0);
            (e.agents[12].x, e.agents[12].y) = (95.5, 34.0);
            e.agents[10].player.injury_proneness = 100;
            e.agents[10].fitness = 0.2;
            e.agents[12].behaviour.reckless_player = Some(e.agents[10].player.id);
            e.foul(12, 10);
            if !e.agents[10].on_pitch {
                assert_eq!(e.restart.as_ref().map(|r| r.kind), Some(RestartKind::Penalty), "box foul with victim off pitch must still award penalty");
                awarded = true;
                break;
            }
        }
        assert!(awarded, "expected at least one seed to injure the victim out of subs");
    }

    #[test]
    fn simulation_booking_restarts_with_defending_free_kick() {
        let mut tested = false;
        for seed in 1..=400u64 {
            let mut cond = conditions(seed);
            cond.referee = RefereeStyle { accuracy: 10, var: 0, consistency: 100, ..Default::default() };
            let mut e = Engine::new(with_bench(1), with_bench(2), cond, false);
            e.restart = None;
            (e.agents[10].x, e.agents[10].y) = (96.0, 34.0);
            (e.agents[12].x, e.agents[12].y) = (95.5, 34.0);
            e.agents[10].player.discipline = 10;
            e.agents[10].player.attributes.flair = 95;
            e.give_ball(10);
            e.foul(12, 10);
            if e.agents[10].yellow > 0 {
                let r = e.restart.as_ref().expect("simulation booking must award a free kick");
                assert_eq!(r.kind, RestartKind::FreeKick);
                assert_eq!(r.team, 1, "free kick after dive must go to defending team");
                tested = true;
                break;
            }
        }
        assert!(tested, "expected at least one seed to trigger a simulation booking");
    }

    #[test]
    fn direct_throw_in_into_goal_awards_goal_kick_or_corner() {
        // Into opponent's goal -> goal kick, no goal.
        let mut e = setup();
        e.ball = Ball::Free;
        e.throw = true;
        e.bx = e.length() - 0.2;
        e.by = e.width() * 0.5;
        e.bz = 1.0;
        e.launch(9, (12.0, 0.0, 0.0), KickKind::Cross, None, (e.length(), e.width() * 0.5));
        assert!(e.kick.from_throw);
        let prev = e.body();
        e.bx = e.length() + 0.5;
        assert!(e.crossed_line(prev));
        assert_eq!(e.goals, [0, 0]);
        assert_eq!(e.restart.as_ref().map(|r| (r.kind, r.team)), Some((RestartKind::GoalKick, 1)));

        // Into own goal -> corner kick for opponent, no own goal.
        let mut e2 = setup();
        e2.ball = Ball::Free;
        e2.throw = true;
        e2.bx = 0.2;
        e2.by = e2.width() * 0.5;
        e2.bz = 1.0;
        e2.launch(9, (-12.0, 0.0, 0.0), KickKind::Pass, None, (0.0, e2.width() * 0.5));
        let prev2 = e2.body();
        e2.bx = -0.5;
        assert!(e2.crossed_line(prev2));
        assert_eq!(e2.goals, [0, 0]);
        assert_eq!(e2.restart.as_ref().map(|r| (r.kind, r.team)), Some((RestartKind::Corner, 1)));
    }

    #[test]
    fn back_pass_allows_headed_pass_and_blocks_throw_in() {
        let mut e = setup();
        let k = e.keeper(0).unwrap();
        (e.agents[k].x, e.agents[k].y) = (6.0, e.width() * 0.5);
        e.agents[k].busy = 0.0;
        e.agents[k].dive = None;

        // Teammate throw-in (even as KickKind::Cross / LongThrow) cannot be handled.
        e.ball = Ball::Free;
        e.throw = true;
        (e.bx, e.by, e.bz) = (6.2, e.width() * 0.5, 0.8);
        e.launch(9, (-4.0, 0.0, 0.0), KickKind::Cross, None, (6.0, e.width() * 0.5));
        assert!(!e.keeper_contact(k), "keeper must not handle a teammate throw-in");

        // Teammate headed pass MAY be handled.
        e.ball = Ball::Free;
        e.headed_kick = true;
        (e.bx, e.by, e.bz) = (6.2, e.width() * 0.5, 0.8);
        e.launch(9, (-4.0, 0.0, 0.0), KickKind::Pass, Some(k), (6.0, e.width() * 0.5));
        assert!(e.keeper_contact(k), "keeper must be allowed to handle a teammate headed pass");
    }

    #[test]
    fn penalty_taker_cannot_double_touch_woodwork_rebound() {
        let mut e = setup();
        let taker = 10;
        let gx = e.length();
        let mid = e.width() * 0.5;
        // Move everyone else far away so only the taker is near the ball.
        for (idx, a) in e.agents.iter_mut().enumerate() {
            if idx != taker {
                (a.x, a.y) = (10.0, 10.0);
            }
        }
        (e.agents[taker].x, e.agents[taker].y) = (gx - 5.0, mid);
        e.dead_ball = true;
        (e.bx, e.by, e.bz) = (gx - 11.0, mid, 0.5);
        e.launch(taker, (20.0, 0.0, 0.0), KickKind::Shot, None, (gx, mid + GOAL_WIDTH * 0.5));
        assert_eq!(e.restart_taker, Some(taker));
        // Simulate hitting the post in crossed_line: restart_taker must persist.
        let prev = BallBody::at(gx - 0.2, mid + GOAL_WIDTH * 0.5, 1.0);
        (e.bx, e.by, e.bz) = (gx + 0.1, mid + GOAL_WIDTH * 0.5, 1.0);
        (e.bvx, e.bvy, e.bvz) = (15.0, 0.0, 0.0);
        assert!(e.crossed_line(prev));
        assert_eq!(e.restart_taker, Some(taker));
        // Ball rolls right onto the taker after > 0.3 s: taker still cannot touch it.
        e.clock += 1.0;
        (e.bx, e.by, e.bz) = (gx - 5.0, mid, 0.2);
        (e.bvx, e.bvy, e.bvz) = (-4.0, 0.0, 0.0);
        assert!(!e.contacts(e.body(), DT / 3.0), "penalty taker must not double-touch own woodwork rebound");
    }
}
