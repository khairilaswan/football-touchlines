//! The agent-based match engine.
//!
//! Every quarter second each of the 22 players perceives the ball and the
//! players around them, decides, and moves. Outcomes come from attributes,
//! fatigue, tactics, weather and the pitch size. The engine records a replay
//! that the 2D viewer plays back; the viewer never changes the result.
//!
//! Before you change anything here, read `docs/match-engine/RULES.md`
//! (no nerfs or hidden dampers, no fixed multipliers on decisions, no dice
//! actions, measure with the realism gates, never push to main).

use super::analysis::{
    self, ActionKind, ActionRecord, DecisionAction, DecisionMoment, FrameRing, MatchAnalysis, OpenOption, PassRecord, Phase, RingSample, SetPieceRecord,
    ShotRecord, TouchRecord,
};
use super::physics::{self, BallBody, PathPoint};
use super::presentation::{bearing, Control, Save, Surface, Move, MoveKind, MOTION_STRIDE};
use super::*;
use crate::model::Position::{self, *};
use crate::rng::Rng;
use crate::tactics::{
    opp_instruction, Amount, Behaviour, BuildUp, CrossEngagement, CrossStyle, CrossTarget, DefendZone, Delivery, Distribution, Focus, FreeKickChoice, GkSpeed,
    GkTarget, LineBehaviour, Marking, MarkingScheme, OnLoss, OnWin, OppInstruction, Overload, OwnBox, Patience, PlanPreset, PostFocus, PressZone, Reception, Role,
    RoutineKind, ShowFoot, Tackling, Task, ThrowStyle, Trap,
};

mod awareness;
mod intent;
mod pds;
pub(crate) mod play;
#[cfg(test)]
mod frequency;
pub(crate) mod roles;

use pds::LiveState;

crate::knobs! {
    CONDITION in "engine", group "match", section "Fitness, home and weather";
    /// Home side's attributes are multiplied by this (not at neutral grounds).
    HOME_ADVANTAGE: f32 = 1.015;
    /// Each point of team plus player mood (-1..+1 each) changes every attribute by this share.
    MOOD_EFFECT: f32 = 0.03;
    /// Share of every attribute lost to tiredness at the fatigue a full 90
    /// minutes usually brings (softened by determination). Tiredness is
    /// slight early on and grows quicker as the legs go.
    pub(super) FATIGUE_LOSS: f32 = 0.12;
    /// Extra share lost from physical attributes (acceleration, agility,
    /// strength, jumping, balance) on top of FATIGUE_LOSS.
    pub(super) PHYS_FATIGUE: f32 = 0.14;
    /// Top speed in m/s: base + pace x this.
    SPEED_BASE: f32 = 5.2;
    /// Top speed added per point of pace (0 to 1).
    SPEED_PACE: f32 = 3.6;
    /// Top speed x (this + SPEED_ENERGY x energy): a tired player slows down.
    SPEED_TIRED: f32 = 0.7;
    /// Share of top speed that depends on energy.
    SPEED_ENERGY: f32 = 0.3;
    /// Top speed in snow is multiplied by this.
    SNOW_SPEED: f32 = 0.92;
    /// Extra pass error in rain, wind (long and short balls) and snow.
    RAIN_PASS: f32 = 0.04;
    /// Extra error on long balls in wind.
    WIND_LONG_PASS: f32 = 0.10;
    /// Extra error on short passes in wind.
    WIND_PASS: f32 = 0.03;
    /// Extra pass error in snow.
    SNOW_PASS: f32 = 0.07;
    /// Energy drains this much faster in hot weather.
    pub(super) HEAT_DRAIN: f32 = 1.25;
    /// Match fitness lost per minute just for being out there, before the
    /// running. All of the drain is x (DRAIN_STAMINA_BASE - DRAIN_STAMINA_CUT x stamina).
    DRAIN_BASE: f32 = 0.0012;
    /// Extra fitness lost per minute at full pressing (the duels and the
    /// stop-start of a press), besides the extra running it brings.
    DRAIN_PRESSING: f32 = 0.0004;
    /// Fitness lost per kilometre run.
    DRAIN_DISTANCE: f32 = 0.012;
    /// Fitness lost per minute for each (m/s above DRAIN_FAST_FROM) squared:
    /// running fast costs far more than jogging.
    DRAIN_FAST: f32 = 0.003;
    /// Speed in m/s above which running costs extra.
    DRAIN_FAST_FROM: f32 = 4.0;
    /// Fitness a player gets back at half-time and before extra time.
    pub(super) BREAK_RECOVERY: f32 = 0.03;
    /// Drain multiplier before stamina.
    DRAIN_STAMINA_BASE: f32 = 1.45;
    /// How much stamina cuts the drain.
    DRAIN_STAMINA_CUT: f32 = 0.75;
    /// How much harder a player told to push hard works off the ball (and
    /// how much less one told to conserve does): his jogging pace, recovery
    /// runs, runs in behind and closing down.
    pub(super) EFFORT_GRAFT: f32 = 0.12;
    /// How much a player's work rate changes his work off the ball.
    pub(super) GRAFT_WORK_RATE: f32 = 0.25;
    /// How much further out a side told to push hard starts closing the
    /// ball down (and how much less far one told to conserve does).
    pub(super) EFFORT_PRESS: f32 = 0.18;
    /// Energy never falls below this.
    pub(super) MIN_ENERGY: f32 = 0.15;
    /// Chance every 10 seconds that a player picks up an injury running (before proneness).
    INJURY_CHANCE: f32 = 0.000_01;
    /// Match rating lost for a booking.
    BOOKING_RATING: f32 = 0.3;
    /// Focus (from shouts) cuts decision noise by up to this share.
    FOCUS_NOISE_CUT: f32 = 0.3;
    /// Fire (from shouts) raises tackles and fouls by up to these shares.
    FIRE_TACKLES: f32 = 0.2;
    /// Fouls added at full fire (Fire up).
    FIRE_FOULS: f32 = 0.35;
    /// Team mood, fire and focus are multiplied by this every match minute (they fade).
    SHOUT_FADE: f32 = 0.93;
}

/// Short-burst energy meter: explosive physical power in short bursts,
/// capped by current match fitness (plus optional DevStudio headroom),
/// drained by sprints/duels (resisted by stamina) and refilled in lulls
/// (driven by natural fitness).
pub(crate) mod energy {
    crate::knobs! {
        KNOBS in "engine.energy", group "match", section "Energy and bursts";
        /// How far above current match fitness the energy cap can reach (0 = hard cap at fitness; 0.15 = 15% above fitness; 1 = always 0-100%).
        pub CAP_HEADROOM: f32 = 0.15 => [0.0, 1.0];
        /// Energy drained per second during an all-out sprint, before stamina scaling.
        pub DRAIN_SPRINT: f32 = 0.085 => [0.0, 0.4];
        /// Energy spent on an explosive action (tackle lunge, aerial leap, power shot, keeper dive), before stamina scaling.
        pub DRAIN_ACTION: f32 = 0.045 => [0.0, 0.25];
        /// Energy drain multiplier before stamina cuts it.
        pub STAMINA_DRAIN_BASE: f32 = 1.45 => [0.5, 2.5];
        /// How much stamina (0 to 1) cuts energy drain.
        pub STAMINA_DRAIN_CUT: f32 = 0.85 => [0.0, 1.4];
        /// Base energy refilled per second while standing or walking, before natural fitness scaling.
        pub REFILL_RATE: f32 = 0.02 => [0.0, 0.25];
        /// Energy refill multiplier before natural fitness adds to it.
        pub NF_REFILL_BASE: f32 = 0.55 => [0.1, 2.0];
        /// How much natural fitness (0 to 1) speeds up energy refill.
        pub NF_REFILL_GAIN: f32 = 0.90 => [0.0, 2.0];
        /// Seconds after a sprint or explosive action before energy begins refilling (shortened by natural fitness).
        pub REFILL_DELAY: f32 = 1.25 => [0.0, 6.0];
        /// Running speed (m/s) above which energy drains instead of refilling.
        pub SPRINT_SPEED: f32 = 5.5 => [2.5, 7.5];
        /// How much an empty energy bar cuts explosive movement (pace, acceleration, agility).
        pub MOVEMENT_IMPACT: f32 = 0.22 => [0.0, 0.6];
        /// How much an empty energy bar cuts non-movement physicals (strength, jumping, balance, shot power, keeper dives). Set to 0 for movement-only.
        pub PHYSICAL_IMPACT: f32 = 0.22 => [0.0, 0.6];
        /// Extra peak physical power when energy is full.
        pub BURST_BOOST: f32 = 0.05 => [0.0, 0.25];
        /// Allow pushing past empty energy by burning match fitness (0 = off / throttle only, 1 = full overdrafting).
        pub OVERDRAFT: f32 = 1.0 => [0.0, 1.0];
        /// Share of explosive physical power retained while overdrafting on empty energy.
        pub OVERDRAFT_POWER_KEEP: f32 = 0.65 => [0.0, 1.0];
        /// Match fitness drain multiplier while overdrafting on empty energy.
        pub OVERDRAFT_FITNESS_MULT: f32 = 3.5 => [1.0, 10.0];
        /// Match injury chance multiplier while overdrafting on empty energy.
        pub OVERDRAFT_INJURY_MULT: f32 = 2.5 => [1.0, 8.0];
    }
}

/// The players of one side on the pitch: a small copyable list that reads
/// like a slice (on-pitch players are always among the first 22 agents).
#[derive(Clone, Copy)]
pub(super) struct Roster {
    ids: [usize; 11],
    len: usize,
}

impl std::ops::Deref for Roster {
    type Target = [usize];
    fn deref(&self) -> &[usize] {
        &self.ids[..self.len]
    }
}

impl std::ops::DerefMut for Roster {
    fn deref_mut(&mut self) -> &mut [usize] {
        &mut self.ids[..self.len]
    }
}

impl IntoIterator for Roster {
    type Item = usize;
    type IntoIter = std::iter::Take<std::array::IntoIter<usize, 11>>;
    fn into_iter(self) -> Self::IntoIter {
        self.ids.into_iter().take(self.len)
    }
}

impl<'a> IntoIterator for &'a Roster {
    type Item = &'a usize;
    type IntoIter = std::slice::Iter<'a, usize>;
    fn into_iter(self) -> Self::IntoIter {
        self.ids[..self.len].iter()
    }
}

/// How tired a player is from his match fitness: 0 when fresh, 0.3 at a
/// fitness of 0.7 (about what a full 90 minutes costs), and growing faster
/// than the fitness falls, so tiredness shows mainly late on.
pub(super) fn tiredness(fitness: f32) -> f32 {
    let t = (1.0 - fitness).max(0.0);
    t * (0.5 + 0.5 * t / 0.3)
}

/// Match fitness a player loses per minute: a little for being out there
/// (more in a pressing side), more for every metre he runs and far more for
/// running fast. `km_per_min` is his running, and `fast2` the mean of
/// (speed - DRAIN_FAST_FROM) squared over the minute, in (m/s) squared. The
/// engine feeds it each player's own running; the quick model the running
/// an ordinary shift in his position brings.
pub(super) fn work_drain(keeper: bool, pressing: f32, km_per_min: f32, fast2: f32, stamina: f32, heat: f32) -> f32 {
    let base = if keeper { DRAIN_BASE() * 0.5 } else { DRAIN_BASE() + DRAIN_PRESSING() * pressing };
    let raw_minute = base + DRAIN_DISTANCE() * km_per_min + DRAIN_FAST() * fast2;
    raw_minute * (DRAIN_STAMINA_BASE() - DRAIN_STAMINA_CUT() * stamina) * heat
}

/// What tiredness leaves of a player overall: every attribute loses a
/// share, and the physical ones (about a third of what makes a player good)
/// lose more.
pub(super) fn fatigue_factor(fitness: f32) -> f32 {
    1.0 - (FATIGUE_LOSS() + 0.35 * PHYS_FATIGUE()) * tiredness(fitness) / 0.3
}

/// Whether fresh legs are worth a change: the substitute, fresh, is worth
/// more than the tired player now, by a margin for the disruption that is
/// larger before the hour. A deep bench changes tired players sooner, a
/// thin one keeps them on longer. Abilities are for the position he would play.
pub(super) fn fresh_legs_pay(tired_ability: f32, tired_fitness: f32, fresh_ability: f32, fresh_condition: f32, minute: f32) -> bool {
    let margin = AI_SUB_MARGIN() + AI_SUB_EARLY() * (70.0 - minute).max(0.0);
    fresh_ability * fatigue_factor(fresh_condition) > tired_ability * fatigue_factor(tired_fitness) * (1.0 + margin)
}

/// How hard a player works off the ball, 1.0 being an ordinary shift: his
/// work rate (0 to 1) and the effort asked of him (-1 conserve, 0 auto,
/// +1 push hard).
pub(super) fn graft_for(work_rate: f32, effort: i8) -> f32 {
    1.0 + GRAFT_WORK_RATE() * (work_rate.min(1.0) - 0.6) + EFFORT_GRAFT() * f32::from(effort)
}

/// Maximum short-burst energy a player can currently refill to, given their match fitness.
pub(super) fn energy_cap(fitness: f32) -> f32 {
    (fitness + energy::CAP_HEADROOM()).clamp(MIN_ENERGY(), 1.0)
}

crate::knobs! {
    GROUND in "engine.ground", group "match", section "Referees and the pitch";
    /// Fouls whistled by the fussiest referee (whistle 100) are x (1 + this); the most lenient (0) x (1 - this).
    pub WHISTLE_RANGE: f32 = 0.3;
    /// Chance a foul in the fouled side's attacking half is waved on for advantage, at advantage 100.
    pub ADVANTAGE_MAX: f32 = 0.3;
    /// The least consistent referee's card decisions swing by up to this share either way.
    pub CARD_NOISE: f32 = 0.5;
    /// Chance a foul in the box is not given as a penalty, for a referee with no accuracy at all (none from accuracy 60 up).
    pub PENALTY_MISS: f32 = 0.3;
    /// Share of goals VAR rules out for a foul or a handball in the build-up.
    pub VAR_FOUL_RATE: f32 = 0.012;
    /// Extra fouls given against the away side by a referee fully swayed by the home crowd (home bias 100).
    pub HOME_BIAS_FOULS: f32 = 0.15;
    /// Extra pass and cross error for every 100 points the pitch is below a good pitch (75).
    pub PITCH_PASS: f32 = 0.06;
    /// Lower first-touch success for every 100 points below a good pitch.
    pub PITCH_TOUCH: f32 = 0.08;
    /// A rolling ball slows this share faster for every 100 points below a good pitch.
    pub PITCH_ROLL: f32 = 0.8;
    /// Injuries are x (1 + this) for every 100 points below a good pitch.
    pub PITCH_INJURY: f32 = 1.5;
    /// Energy drains x (1 + this) for every 100 points below a good pitch (heavy going).
    pub PITCH_DRAIN: f32 = 0.4;
    /// Metres from goal beyond which a foul is never judged to deny an obvious goal-scoring chance.
    pub DOGSO_MAX_DIST: f32 = 32.0;
    /// Metres from goal the referee pictures the attacker shooting from when he judges a breakaway.
    pub DOGSO_SHOOT_AT: f32 = 12.0;
    /// Least chance of scoring (xG from that shooting spot, with nobody closing) that still counts as an obvious chance.
    pub DOGSO_MIN_XG: f32 = 0.08;
    /// Seconds: a defender who would reach the attacker's line to goal within this of the attacker could still have stopped him, so it is no clear chance.
    pub DOGSO_COVER: f32 = 0.25;
}

/// Touchline shouts and dressing-room talks: what each tone adds to team
/// mood, fire and focus (-1..+1), by the score.
pub(crate) mod shouts {
    crate::knobs! {
        KNOBS in "engine.shouts", group "matchday", section "Touchline shouts";
        /// Team talks count this much more than a shout.
        pub TEAM_TALK_WEIGHT: f32 = 1.5;
        /// Minute after which "late in the match" shouts apply.
        pub LATE_MINUTE: f32 = 70.0;
        /// Encourage: team mood when level or behind / when ahead.
        pub ENCOURAGE_NOT_AHEAD: f32 = 0.5;
        /// Encourage when ahead: team mood.
        pub ENCOURAGE_AHEAD: f32 = 0.2;
        /// Praise: team mood when level or ahead / when behind (complacent).
        pub PRAISE_NOT_BEHIND: f32 = 0.5;
        /// Praise when behind: team mood (it rings hollow).
        pub PRAISE_BEHIND: f32 = -0.2;
        /// Demand more: (team mood, fire) when behind and when level; mood when ahead.
        pub DEMAND_BEHIND: (f32, f32) = (0.55, 0.15);
        /// Demand more when level: (team mood, fire).
        pub DEMAND_LEVEL: (f32, f32) = (0.25, 0.1);
        /// Demand more when ahead: team mood (feels unfair).
        pub DEMAND_AHEAD: f32 = -0.3;
        /// Fire up: (team mood, fire).
        pub FIRE_UP: (f32, f32) = (0.2, 0.6);
        /// Rage when behind: (team mood, fire).
        pub RAGE_BEHIND: (f32, f32) = (0.15, 0.5);
        /// Rage when level or ahead: (team mood, fire).
        pub RAGE_NOT_BEHIND: (f32, f32) = (-0.6, 0.3);
        /// Rage: focus lost either way.
        pub RAGE_FOCUS: f32 = -0.15;
        /// Calm down: team mood (more with 2+ cards), fire and focus.
        pub CALM: f32 = 0.1;
        /// Calm down with two or more cards: team mood.
        pub CALM_CARDS: f32 = 0.3;
        /// Calm down: fire.
        pub CALM_FIRE: f32 = -0.6;
        /// Calm down: focus.
        pub CALM_FOCUS: f32 = 0.2;
        /// Focus: (team mood, focus), and late on when winning.
        pub FOCUS: (f32, f32) = (0.15, 0.6);
        /// Focus late on when winning: (team mood, focus).
        pub FOCUS_LATE_LEAD: (f32, f32) = (0.3, 0.8);
    }
}

/// The bench running parts of the touchline for a human manager
/// (substitutions, shouts, the half-time talk) from the staff duties.
pub(crate) mod touchline {
    crate::knobs! {
        KNOBS in "engine.bench", group "matchday", section "Bench duties";
        /// Until this minute the bench keeps one change back for an injury, when asked to.
        pub KEEP_ONE_UNTIL: f32 = 85.0;
        /// How far (in energy) the weakest reader of the game misjudges tiredness.
        pub MISREAD: f32 = 0.15;
        /// A bold bench sends on another forward when behind after this minute.
        pub BOLD_MINUTE: f32 = 62.0;
        /// Minutes between the bench's shouts.
        pub SHOUT_EVERY: f32 = 12.0;
        /// Chance the weakest reader of the game shouts the wrong thing.
        pub WRONG_SHOUT: f32 = 0.25;
        /// How much the bench's half-time talk carries next to the manager's own.
        pub TALK_WEIGHT: f32 = 0.8;
    }
}

/// A word with one player on the pitch: the player mood it adds, judged on
/// his match rating so far.
pub(crate) mod one_to_one {
    crate::knobs! {
        KNOBS in "engine.talk", group "matchday", section "One-to-one talks";
        /// Ratings that count as playing well, OK, struggling and poorly.
        pub GOOD_RATING: f32 = 7.0;
        /// Rating that counts as playing OK.
        pub OK_RATING: f32 = 6.4;
        /// Rating below which a player is struggling.
        pub STRUGGLING_RATING: f32 = 6.6;
        /// Rating below which a player is playing poorly.
        pub POOR_RATING: f32 = 6.3;
        /// Composure a player needs to be stung (not rattled) by Demand more.
        pub CALM_ENOUGH: f32 = 0.6;
        /// Below this composure a booked player is wound up by Fire up.
        pub HOTHEAD_COMPOSURE: f32 = 0.45;
        /// Praise when he is playing well: his mood.
        pub PRAISE_PLAYING_WELL: f32 = 0.6;
        /// Praise when he is playing OK.
        pub PRAISE_OK: f32 = 0.3;
        /// Praise when he knows he is playing badly.
        pub PRAISE_PLAYING_BADLY: f32 = -0.2;
        /// Encourage when he is struggling.
        pub ENCOURAGE_STRUGGLING: f32 = 0.5;
        /// Encourage otherwise.
        pub ENCOURAGE: f32 = 0.2;
        /// Demand more stings a composed, poor player into action.
        pub DEMAND_STINGS: f32 = 0.5;
        /// Demand more rattles a nervous, poor player.
        pub DEMAND_RATTLES: f32 = -0.3;
        /// Demand more when he is playing OK.
        pub DEMAND_OK: f32 = 0.2;
        /// Demand more when he is playing well (unfair).
        pub DEMAND_UNFAIR: f32 = -0.4;
        /// Fire up on a booked hot-head.
        pub FIRE_UP_BOOKED: f32 = -0.2;
        /// Rage at a composed player having a poor game / at anyone else.
        pub RAGE_STINGS: f32 = 0.2;
        pub RAGE: f32 = -0.6;
        /// Fire up otherwise.
        pub FIRE_UP: f32 = 0.25;
        /// Calm down on a booked player.
        pub CALM_BOOKED: f32 = 0.3;
        /// Calm down on a calm player.
        pub CALM: f32 = 0.05;
        /// Focus when he is struggling.
        pub FOCUS_STRUGGLING: f32 = 0.3;
        /// Focus otherwise.
        pub FOCUS: f32 = 0.1;
    }
}

/// Seconds of match time per step.
const DT: f32 = 0.1;
/// Steps per second.
const HZ: u32 = 10;
const MOVEMENT_STEPS: u32 = 3;
const FINE_STRIDE: usize = 47 * MOVEMENT_STEPS as usize;
const FRAME_EVERY: u32 = 1; // 10 frames per second of match time
const GOAL_HEIGHT: f32 = 2.44;
const HALF_SECONDS: f32 = 45.0 * 60.0;
const EXTRA_HALF_SECONDS: f32 = 15.0 * 60.0;
const GOAL_WIDTH: f32 = 7.32;
crate::knobs! {
    KEEPER_DIST in "engine.keeper", group "match", section "Keeper distribution";
    /// Seconds a keeper told to throw quickly holds the ball before releasing it.
    QUICK_THROW_HOLD: f32 = 0.5 => [0.2, 2.0];
    /// Furthest a quick throw goes, in metres.
    QUICK_THROW_REACH: f32 = 38.0 => [15.0, 50.0];
    /// Share of goal kicks a keeper told to mix it sends long, before his
    /// side's style and the opponent's press are counted.
    GOAL_KICK_LONG: f32 = 0.45 => [0.0, 1.0];
}

crate::knobs! {
    KNOBS in "engine", group "match", section "Engine core";
    /// Substitutions each side may make in a match.
    pub(super) MAX_SUBS: u8 = 5;
    /// How much more a fresh substitute must be worth than the tired player
    /// he would replace (each player's ability for the position times what
    /// tiredness leaves of it) before a computer manager makes the change.
    pub(super) AI_SUB_MARGIN: f32 = 0.03;
    /// The extra margin for each minute before 70: a manager holds his
    /// changes for later needs, so changes for tiredness rarely come before
    /// the hour.
    pub(super) AI_SUB_EARLY: f32 = 0.006;
    /// Minutes a computer manager waits between changes for tired players.
    pub(super) AI_SUB_GAP: f32 = 6.0;
    /// Minute from which a computer manager has substitutes warming up for
    /// the changes he may make (the first come from the 55th).
    AI_WARM_FROM: f32 = 47.0;
    /// Substitutes a computer manager has warming up at once.
    AI_WARMING: u8 = 3;
    /// Average outfield condition below which a computer manager tells
    /// his side to save its legs.
    AI_TIRED_LEGS: f32 = 0.74;
    /// Seconds between shouts for one side before a new shout has full effect.
    SHOUT_GAP: f32 = 15.0 * 60.0;
    /// Match minutes of warming up before a substitute is fully sharp.
    SUB_WARM_MINUTES: f32 = 4.0;
    /// Mood a fully warmed-up substitute brings on (shouts are about 0.2 to 0.6).
    SUB_WARM_LIFT: f32 = 0.12;
    /// Warming up for longer than this costs a little energy.
    SUB_WARM_TOO_LONG: f32 = 25.0;
    /// Seconds a goal is celebrated before the players go back for the
    /// kick-off (more for an equaliser or a lead, less when well ahead).
    CELEBRATE_SECONDS: f32 = 8.0;
    /// Metres the scorer runs off towards the corner flag.
    CELEBRATE_RUN: f32 = 20.0;
    /// Team-mates within this many metres of the scorer run to join him.
    CELEBRATE_JOIN: f32 = 35.0;
    /// Seconds after a goal or sending-off during which a shout has full effect.
    SHOUT_BIG_WINDOW: f32 = 120.0;
    /// Share of a shout's effect when it comes too soon after the last one.
    SHOUT_REPEAT_POWER: f32 = 0.35;
    /// Match seconds an injured player on a human-managed side waits for the
    /// manager before the assistant replaces them.
    INJURY_GRACE: f32 = 30.0;
    /// Seconds a team takes to move from one shape to the other when the ball
    /// changes hands.
    SHAPE_SHIFT: f32 = 4.0;
    /// Calibration: shots below this expected-goal value are not taken.
    MIN_SHOT_XG: f32 = 0.025;
    /// Calibration: interception strength on passes.
    INTERCEPT: f32 = 0.1;
    /// Calibration: how strongly a defender contests a pass he can reach.
    CONTEST: f32 = 0.5;
    /// Calibration: the direction error of the best passers, in radians.
    PASS_ERROR: f32 = 0.018;
    /// How often a ground pass is scuffed, off line and badly weighted,
    /// for each unit of (1.05 - passing) squared times (d / 60) ^ 1.6:
    /// about 2 to 3 in 100 for a typical top-flight passer (passing 70) on
    /// a 13 m ball, near none for the best, one in five for the worst.
    SCUFF: f32 = 1.8;
    /// A man on him adds to a scuff as this much of `(d / 60) ^ 1.6` per
    /// unit of pressure.
    SCUFF_PRESSURE: f32 = 0.09;
    /// How far wrong the easiest scuffed pass goes, as a share of the worst
    /// one: a short ball with nobody on him is only a little off, a long
    /// one or one hit under pressure goes badly astray.
    SCUFF_EASY: f32 = 0.5;
    /// Calibration: the direction error of the best finishers, in radians.
    SHOT_ERROR: f32 = 0.135;
    /// How much a shooter's angle of error shrinks with distance beyond
    /// the box, as he sets himself for a long shot: 0 keeps the angle, so
    /// his miss at the goal grows with the distance; 1 keeps the miss at
    /// the goal what it is from the edge of the box.
    LONG_SHOT_SET: f32 = 1.0;
    /// Calibration: how often a first touch is not clean, for a ball as
    /// hard to kill as a fizzed pass coming straight at him.
    TOUCH_ERROR: f32 = 0.22;
    /// How much harder a ball is to control when it comes across him or
    /// over his shoulder than one he faces (a ball from straight behind
    /// is this much harder again than one he has in front of him).
    TOUCH_AWKWARD: f32 = 0.6;
    /// Share of touches that are not clean which get away from him
    /// altogether with nobody near him. The rest are heavy: he keeps the
    /// ball, but it sits a yard off him for a moment, and a man close to
    /// him can nick it.
    TOUCH_LOOSE: f32 = 0.25;
    /// How much looser the ball sits on a player after a heavy touch he
    /// keeps, until he has it under control.
    HEAVY_LOOSE: f32 = 0.35;
    /// How much likelier a touch is to be unclean when the ball is met at
    /// full stretch (a leg out, 1 m off him) rather than on his body.
    TOUCH_STRETCH: f32 = 0.25;
    /// How much likelier an unclean touch at full stretch gets away from
    /// him altogether: a poke, not a touch.
    LOOSE_STRETCH: f32 = 0.7;
    /// Seconds a typical top-flight player (decisions and anticipation
    /// about 70) takes to read his options once the ball is his, facing
    /// up the pitch with a team-mate free: the look he still needs after
    /// whatever he saw while the ball was on its way. Facing his own goal,
    /// with nobody free, or for a poorer reader of the game it is longer;
    /// a man arriving on him cuts it short (`HURRY_USE`).
    HOLD_TIME: f32 = 1.6;
    /// How much longer the look takes with his back to the way he is
    /// playing: 1 + this at worst, as he has to turn to see the pitch.
    LOOK_TURN: f32 = 0.5;
    /// How much longer it takes with no team-mate free (none with an
    /// opponent within 3.5 m): 1 + this, less a third of it for each one
    /// free, down to nothing with three.
    LOOK_SEARCH: f32 = 0.4;
    /// How much a reader of the game (decisions and anticipation) speeds
    /// up the look, per point above a typical 0.7; a poor one is slower.
    LOOK_READ: f32 = 1.2;
    /// Share of a pass's time in the air a player spends looking round
    /// before it gets to him (times his anticipation), taken off the look
    /// he needs once he has it.
    LOOK_SCAN: f32 = 0.5;
    /// Fewest seconds before a player who has just got the ball makes his
    /// first choice.
    LOOK_MIN: f32 = 0.2;
    /// A man is on the carrier when he is this close: within reach of the ball.
    HURRY_REACH: f32 = 1.8;
    /// Metres a second a man not yet running at the carrier is reckoned to
    /// close at, as he can set off at once.
    HURRY_SETOFF: f32 = 2.0;
    /// Share of the time before a man gets to him that a carrier of
    /// typical composure (0.7) lets pass before he chooses; more for a cool
    /// head, less for a nervy one (`HURRY_COOL` per point).
    HURRY_USE: f32 = 0.6;
    /// See `HURRY_USE`.
    HURRY_COOL: f32 = 0.5;
    /// How much later a carrier who does not look round (anticipation 0)
    /// feels a man coming from behind his back: his arrival time grows by
    /// up to this share.
    HURRY_BLIND: f32 = 0.6;
    /// Fewest seconds between one choice and the next when a man is on
    /// him: a look round takes that long.
    HURRY_MIN: f32 = 0.4;
    /// Metres of the first touch a carrier takes while he still makes his
    /// first choice: into the space he has seen, on the half-turn if that
    /// is where it is. He does not run on with it until he chooses to.
    SETTLE_STEP: f32 = 1.5;
    /// How much of his look a man who takes the ball on the move goes on
    /// at his own pace for: 1 is all of it, so he is still in his stride
    /// when he makes that choice and does not stop to look up.
    SETTLE_STRIDE: f32 = 1.0;
    /// Calibration: how far a poor cross lands from where it was aimed, in metres.
    CROSS_SPREAD: f32 = 7.5;
    /// Share of kicks a player makes with his weaker foot with nobody near.
    WEAK_BASE: f32 = 0.12;
    /// Extra share of weaker-foot kicks with a man right on him.
    WEAK_PRESSED: f32 = 0.3;
    /// How much a weak foot spreads a kick: the error grows by this times
    /// how far the foot is below 85.
    WEAK_FOOT: f32 = 1.0;
    /// Calibration: how surely a keeper stops a shot he gets his hands to.
    SAVE_BASE: f32 = 1.08;
    /// How much harder a shot is to keep out the further the keeper has to
    /// stretch for it. At full stretch he gets his fingertips to it, and it
    /// can still go in.
    SAVE_STRETCH: f32 = 0.55;
    /// Metres an average keeper's body travels sideways in a dive. His hands
    /// reach a metre or so beyond it.
    DIVE_TRAVEL: f32 = 1.35;
    /// Metres a second an average keeper's body moves in a dive.
    DIVE_SPEED: f32 = 4.0;
    /// Metres a second a keeper moves across his goal before he dives, when
    /// a shot from further out gives him the time.
    KEEPER_STEP: f32 = 2.5;
    /// Calibration: how surely a defender who can reach a ground pass's line in
    /// time is expected to cut it out.
    INTERCEPT_GROUND: f32 = 1.0;
    /// Calibration: how much a player trusts a long ball to stick, before the
    /// defenders around the target are counted. Only throw-ins still use
    /// this and LOFT_READ: `air_ball` reads every other ball in the air.
    LONG_BALL: f32 = 0.75;
    /// Calibration: how much a player trusts a shorter ball he has to clip
    /// over a man, before the defenders around the target are counted.
    LOFT_READ: f32 = 0.65;
    /// How much more a side set up to defend prefers the pass that is sure
    /// to arrive (beyond what losing the ball costs, which every pass
    /// already counts), and how much more an attacking side gambles: the
    /// preference is this times (0.5 - mentality), so a balanced side
    /// plays every pass at its worth.
    SAFE_MENTALITY: f32 = 1.0;
    /// The same preference for each goal a side is ahead (a gamble for
    /// each goal behind), growing over the second half: a lead late on is
    /// protected, a deficit late on is chased.
    SAFE_SCORE: f32 = 0.15;
    /// The same preference for a player under pressure, for each unit of
    /// pressure times how far his composure falls short: a nervy player
    /// with a man on him takes the sure ball, a cool one plays what is on.
    SAFE_NERVES: f32 = 0.6;
    /// The share of passes a team keeps when it clears its lines upfield (a
    /// long, contested ball: about the engine's long-ball completion).
    CLEAR_KEEP: f32 = 0.4;
    /// The chance, at full pressure, that a player receiving the ball in his
    /// own third loses it before he can play it on.
    NEXT_PASS_LOSS: f32 = 0.3;
    /// How much of a player's misreading of an option carries over from
    /// one look to the next while he keeps the ball (0: every look is read
    /// afresh; 1: he never revises it).
    READ_STICK: f32 = 0.8;
    /// How wrong a typical decision-maker reads the odds of an option (a
    /// pass arriving, a shot going in, getting past his man, keeping the
    /// ball another moment): the spread of his error on the log-odds. A
    /// sure thing stays near sure, a coin flip can look like a good bet
    /// or a bad one. Poorer decision-makers, tired or rattled players
    /// misread more (the decision haze).
    READ_LOGIT: f32 = 0.4;
    /// Most metres a carrier with open grass ahead of him works the ball
    /// forward while he takes another look: what keeping it is worth is
    /// where he will be then.
    HOLD_DRIFT: f32 = 3.0;
    /// Metres a carrier who holds the ball with a man near him steps away
    /// from the man each look, keeping his body between man and ball.
    SHIELD_STEP: f32 = 1.2;
    /// Metres within which a man near a carrier who holds the ball makes
    /// him protect it rather than walk on into the man.
    HOLD_ROOM: f32 = 3.5;
    /// Seconds a carrier protecting the ball waits before he looks again
    /// for the lay-off or the turn.
    SHIELD_LOOK: f32 = 0.4;
    /// How much a carrier's flair changes his appetite for taking on a man
    /// in his way, around an average player (flair 0.5): his chance of
    /// getting past is already read from his dribbling against the man's
    /// tackling, and his habits and role come on top.
    TAKE_ON_FLAIR: f32 = 0.5;
    /// Calibration: how often a tackle that does not win the ball leaves the
    /// tackler beaten, for evenly matched players.
    BEATEN: f32 = 0.4;
    /// Seconds a player takes to bring a ball he has just received fully
    /// under control. Until then a heavier first touch leaves it looser for
    /// a tight marker to nick.
    SETTLE_TIME: f32 = 1.6;
    /// Calibration: how near a shot's path a defender has to be to get a block in.
    BLOCK_REACH: f32 = 0.95;
    /// Calibration: how often a defender gets a block in when the shot is not straight at him.
    BLOCK_RATE: f32 = 1.0;
    /// Metres further a defender who reads a shot as it is shaped can
    /// stretch or slide to block it, once he has had time to move.
    BLOCK_SLIDE: f32 = 0.8;
    /// How much of its speed into a player's body a ball keeps coming
    /// straight back off it.
    BLOCK_BOUNCE: f32 = 0.35;
    /// How much of its speed along a player's body a ball keeps when it
    /// catches the side of him. A ball that grips the surface it skims
    /// starts to spin and keeps three fifths.
    BLOCK_GRIP: f32 = 0.65;
}
crate::knobs! {
    DEFEND in "engine.defend", group "match", section "Defending";
    /// Metres midfielders keep goal-side of the ball once it is in their
    /// own half (further up the pitch they may stand level with it).
    GOAL_SIDE: f32 = 5.0;
    /// While the ball is around the box the back line holds at this share
    /// of the ball's distance from the goal line (between 4.5 and 14 m),
    /// rather than following the forwards back onto the goal line.
    HOLD_LINE: f32 = 0.6;
    /// Fewest metres between the back line and the midfield in front of it.
    LINE_GAP_MIN: f32 = 4.0;
    /// Metres from the spot he guards within which a zonal defender picks up
    /// an opponent (a third more with the ball near his goal).
    ZONE_REACH: f32 = 10.0;
    /// Metres within which a man-marker picks up an opponent, judged half
    /// from where he stands and half from his place in the shape.
    MAN_REACH: f32 = 16.0;
    /// Metres a zonal defender steps out of the space he guards, towards
    /// the halfway line, to meet a man; past that he stays in front of it.
    ZONE_STEP: f32 = 3.0;
    /// Metres beyond the ball (towards the halfway line) within which an
    /// opponent is picked up at all; further off he is no danger yet.
    MARK_AHEAD: f32 = 20.0;
    /// Metres' preference a defender gives the man he already has, so that
    /// pairs hold until a runner is passed on.
    MARK_STICK: f32 = 6.0;
    /// How much narrower the block gets with the ball around its own box
    /// (0 keeps its width): there it covers the goal, not the touchlines.
    BOX_NARROW: f32 = 0.5;
    /// Metres' preference the player already closing the carrier down
    /// keeps, so that he sees the job through instead of handing it to a
    /// team-mate every few steps.
    PRESS_STICK: f32 = 4.0;
    /// Metres from his own goal inside which a striker no longer follows a
    /// man: there he hands him on to the midfield and stays up as an outlet.
    FORWARD_DROP: f32 = 35.0;
    /// Metres from his own goal inside which a man running at it with the
    /// ball and nobody on him is always met by the defender in front of him.
    ENGAGE_RUN: f32 = 50.0;
    /// Metres the defender in front will come out to meet such a runner.
    ENGAGE_RANGE: f32 = 22.0;
    /// How urgent a recovery run must be (0 to 1) before a player goes
    /// flat out for it, rather than at a hard but sustainable pace.
    RECOVER_FLAT: f32 = 0.7;
    /// How far past his usual top speed a player can push, from his
    /// reserves, on a flat-out recovery run.
    RECOVER_BURST: f32 = 0.05;
    /// How square in front of the man on the ball (cosine of the angle off
    /// the line to goal) a defender must be before he settles into a
    /// jockey; short of that he hurries across into the line first. -1
    /// (any goal-side spot will do) turns this off.
    IN_LINE: f32 = 0.95;
    /// Seconds ahead a keeper reads a man running at his goal with the
    /// ball, to be set for the shot when it comes (more with anticipation).
    KEEPER_READ: f32 = 0.4;
    /// How briskly a keeper near the action steps across to his spot
    /// (metres per second for each metre he is out of place).
    KEEPER_SET: f32 = 5.0;
}
crate::knobs! {
    KNOBS_2 in "engine", group "match", section "Engine core";
    /// Calibration: metres a jockeying defender closes on the carrier with each
    /// look (five a second).
    JOCKEY: f32 = 0.6;
    /// How far behind the carrier, towards goal, the covering defender sits.
    COVER_GAP: f32 = 6.0;
    /// Most players from one side who go for a loose ball or a cross at once.
    MAX_CHASERS: usize = 2;
    /// Closest two team-mates stand to each other while waiting for a restart
    /// (a wall excepted).
    RESTART_GAP: f32 = 2.4;
    /// How far, in metres, a player shifts about his spot while the ball
    /// is dead and waits to be played.
    RESTART_DRIFT: f32 = 0.5;
    /// How far an attacker in the box moves about at a corner or a free
    /// kick into the box, to lose his marker.
    RESTART_JOSTLE: f32 = 1.5;
    /// Metres an attacker in the box moves across to get away from a man
    /// marking him tightly while a team-mate has the ball near the box.
    BOX_SHAKE: f32 = 2.5;
    /// Calibration: the raw score an average performance earns.
    RATING_MID: f32 = 6.95;
    /// Calibration: how far a point of raw score moves the published rating.
    RATING_SPREAD: f32 = 0.9;
    /// Calibration: seconds a tightly marked player needs to turn and shoot.
    TURN_TIME: f32 = 1.0;
    /// Calibration: how often defenders go in for the ball.
    TACKLE_RATE: f32 = 1.0;
    /// Calibration: share of top speed a player keeps with the ball at his feet
    /// (dribbling adds up to a quarter more).
    CARRY_SPEED: f32 = 0.48;
    /// Within this many metres of goal defenders mark attackers man for man.
    MARK_ZONE: f32 = 27.0;
    /// How deep (share of the pitch from their own goal line) centre-forwards
    /// hold when their side defends deep: the top of the block, ready to
    /// press the ball back out or to break. A defensive mentality and a
    /// tracking role bring them deeper.
    FORWARD_HOLD: f32 = 0.40;
    /// Metres from his own goal within which the ball is close enough for
    /// a player caught upfield to sprint back flat out; further away he
    /// runs back less hard, and a midfielder or forward jogs.
    RECOVERY_DANGER: f32 = 30.0;
    /// Seconds' start a player wants over the nearest opponent when he
    /// goes for a free ball. With more than that in hand he runs only as
    /// hard as he needs to; with less, it is a race and he goes flat out.
    CHASE_MARGIN: f32 = 0.8;
    /// A pass is left to the man it is for until an opponent will be on it
    /// this many seconds before him; then a team-mate who can get to it
    /// sooner than he can goes as well.
    BEATEN_BY: f32 = 0.1;
    /// How many of the other side can be goal-side of the ball when it is
    /// won for the forwards still to sprint on the break: with fewer back
    /// it is a counter, with more the side builds instead.
    BREAK_BACK: f32 = 7.0;
    /// Metres the back line drops off when nobody is closing down the man
    /// on the ball and he could play it in behind them.
    LINE_DROP: f32 = 6.0;
    /// Metres the back line steps up together when the man on the ball is
    /// closed down, has his back to goal or has just had it played back.
    LINE_STEP: f32 = 3.0;
    /// Calibration: how often a challenge is a foul.
    FOUL_RATE: f32 = 1.8;
    /// Share of challenges in his own box a defender makes on his feet
    /// (blocking, jockeying) rather than going to ground, before his read
    /// of the game: base + BOX_STAND_READ x (decisions + composure) / 2.
    BOX_STAND: f32 = 0.55;
    /// Extra share on his feet for the best reader of the game, in the box
    /// or on a booking.
    BOX_STAND_READ: f32 = 0.45;
    /// Share of challenges a defender already on a booking makes on his
    /// feet, before his read of the game.
    BOOKED_STAND: f32 = 0.4;
    /// Share of challenges on his feet for a defender who can see that a
    /// foul would deny a clear chance (a straight red), before his read of
    /// the game.
    LAST_MAN_STAND: f32 = 0.4;
    /// A challenge made on his feet is a foul this share as often as one
    /// going to ground.
    STAND_FOUL: f32 = 0.1;
    /// ...and wins the ball this much less often.
    STAND_WIN: f32 = 0.1;
    /// Calibration: how often a foul is a card.
    CARD_RATE: f32 = 1.0;
    /// Seconds over which a player's misreading of an option fades while
    /// he keeps the ball: a moment later he sees much what he saw, but a
    /// few seconds on the picture has changed and he reads it afresh.
    READ_FADE: f32 = 1.5;
    /// Most metres a carrier protecting the ball gives up towards his own
    /// goal with each step: he rolls it across, he does not back off.
    SHIELD_BACK: f32 = 0.3;
    /// Seconds ahead a carrier deciding whether to keep the ball looks at
    /// where the men around him will be.
    HOLD_AHEAD: f32 = 0.6;
    /// Seconds a team-mate keeps the ball before the nearest team-mates
    /// come to show for it (0.8 s once a man is within `HOLD_ROOM` of him).
    SUPPORT_AFTER: f32 = 2.5;
    /// How many team-mates come to show for a carrier who needs help.
    SUPPORT_N: usize = 2;
    /// Seconds between a supporting team-mate's choices of spot.
    SUPPORT_LOOK: f32 = 1.0;
    /// Metres within which a team-mate comes to show for the carrier.
    SUPPORT_RANGE: f32 = 25.0;
    /// How far behind the ball, in metres, the full-back on its side of the
    /// pitch follows an attack up his flank.
    FULL_BACK_FOLLOW: f32 = 14.0;
    /// A full-back runs past a team-mate who has the ball on his flank when
    /// being found up there is worth this much more than where he is (in
    /// scoring chance, see `worth`). A harder worker, a more attacking
    /// side and a player told to overlap go for less.
    OVERLAP_GAIN: f32 = 0.0035;
    /// Share of that a full-back told to overlap or underlap needs.
    OVERLAP_TOLD: f32 = 0.4;
    /// Metres past the man on the ball an overlapping run is aimed.
    OVERLAP_AHEAD: f32 = 10.0;
    /// Seconds within which he has to be able to get there to set off: the
    /// man on the ball will not wait longer.
    OVERLAP_TIME: f32 = 4.0;
    /// Seconds over which a side can compare the space it has now to
    /// the press it just faced, including a short pass and first touch.
    PRESS_MEMORY: f32 = 3.0;
    /// Metres of movement from a scanned passing option before the
    /// remembered angle is no longer useful.
    SCAN_SHIFT: f32 = 9.0;
    /// Seconds before an unrefreshed shoulder check loses its value.
    SCAN_LIFE: f32 = 2.0;
    /// Seconds gained or lost in recall per unit of concentration
    /// and judgement above or below a typical reader.
    SCAN_RECALL: f32 = 1.0;
    /// Metres behind the shoulder within which a player checks for a
    /// closing marker as well as a passing outlet.
    SHOULDER_RANGE: f32 = 8.0;
    /// Seconds a covering defender can look ahead along a visible run.
    /// The pass flight and his anticipation limit the projection too.
    COVER_FORECAST: f32 = 0.6;
    /// Speed in m/s below which a ground delivery arrives within running
    /// pace, giving a nearby defender time to close the receiver.
    PRESS_SLOW_BALL: f32 = 5.0;
    /// The first presser goes round level with the carrier, to block a
    /// square pass back, only with a team-mate this close (metres) to the
    /// carrier on the way to goal; otherwise he stays goal-side himself
    /// and only leans towards that pass.
    PRESS_CURVE_COVER: f32 = 12.0;
    /// Metres over which the carrier has an immediate short outlet.
    PRESS_OUTLET: f32 = 14.0;
    /// Half-width in metres a defender can screen across a short pass.
    PRESS_SCREEN: f32 = 1.5;
    /// Fraction of the goalward axis a receiver faces back along before
    /// a presser can close on the blind side.
    PRESS_TURNED: f32 = 0.5;
    /// Minimum separation in metres between a new support spot and
    /// another team-mate already offering a pass in the same space.
    OFFER_SPACE: f32 = 4.0;
    /// Outside lane as a fraction of pitch width, measured from
    /// either touchline. Preserve the weak-side outlet in this lane.
    OUTLET_WIDTH: f32 = 0.25;
    /// Seconds before the nearest opponent can reach a carrier under which
    /// his team-mates come to show for him at once, not after
    /// `SUPPORT_AFTER`: the press is on its way.
    SUPPORT_SOON: f32 = 2.5;
    /// Building from the back, the share of the ball's distance from the
    /// middle by which the centre-backs and holding midfielders slide
    /// across with it, on top of the whole side's shift.
    BUILD_SLIDE: f32 = 0.18;
    /// Estimated horizontal speed in m/s for a lofted delivery. Ground
    /// passes use the rolling model and the team's tempo instead.
    PASS_PACE: f32 = 15.0;
    /// Seconds a receiver takes to bring the ball under control.
    RECEIVE_CONTROL: f32 = 0.6;
    /// Metres a second a receiver carries the ball on into open grass.
    CARRY_PACE: f32 = 5.5;
    /// Most metres a receiver is counted to carry it on before he is met.
    RECEIVE_DRIFT: f32 = 10.0;
    /// Deepest a side in possession stands, as a share of the pitch from
    /// its own goal line (about 10 m): building from the back nobody waits
    /// for the ball on his own goal line.
    POSS_FLOOR: f32 = 0.1;
    /// Metres from a touchline or the byline inside which a carrier with a
    /// man on him and nowhere to go is pinned: the presser goes in and a
    /// second man comes to help.
    PIN_EDGE: f32 = 5.0;
    /// Metres off the man a presser closes to once the carrier is pinned.
    PIN_GAP: f32 = 0.8;
    /// How square in front of a carrier (cosine of the angle off the way
    /// he is going) a man within a stride must be to block his path and
    /// slow him to a shuffle. A man at his shoulder is a race, not a wall.
    BLOCK_CONE: f32 = 0.6;
    /// Seconds ahead a carrier thinking of holding the ball looks at who
    /// will be back goal-side of him by the time he looks again.
    RECOVER_LOOK: f32 = 1.0;
    /// Share of what his spot is worth that each man who gets back
    /// goal-side of the carrier while he holds the ball takes away. Holding
    /// on gives the chasers time; running on, or shooting, does not.
    HOLD_RECOVER: f32 = 0.5;
    /// How much easier a man who chases a carrier from behind or from the
    /// side is to hold off than one who gets set in front of him: he can
    /// still catch him and go through the back of him, but he is not a
    /// man to take on.
    CHASE_DUEL: f32 = 0.3;
    /// Metres from goal inside which a carrier with no outfielder goal-side
    /// of him runs at the goal rather than down his channel.
    THROUGH_RUN: f32 = 40.0;
    /// Metres ahead of a team-mate beyond which a pass to him is a ball
    /// into space, a race for it with the defenders.
    RACE_LEAD: f32 = 3.0;
    /// Seconds a passer wants the runner to get to a ball into space before
    /// any defender can; short of that he plays it shorter, into the runner's
    /// path, where he can.
    RACE_MARGIN: f32 = 0.2;
    /// How surely a passer reads that a ball into space will be lost when a
    /// defender wins the race to it.
    RACE_READ: f32 = 0.9;
    /// How often a team-mate with all the time in the world takes a ball in
    /// the air under control, as a passer knows it. This and the AIR_ and
    /// SECOND_ numbers below are what became of 22,500 lofted passes in the
    /// engine, many of them picked at random: measure them again when aerial
    /// play or first touches change.
    AIR_CLEAN: f32 = 0.57;
    /// The share of those he loses when a defender meets the ball with him:
    /// a header or a stretch, not a ball at his feet.
    AIR_DUEL: f32 = 0.81;
    /// Seconds of start on the defender that cut that share to a third.
    AIR_DUEL_TIME: f32 = 0.74;
    /// The share he loses when the keeper is out to meet it with him.
    AIR_KEEPER: f32 = 0.71;
    /// Seconds of start on the keeper that cut that share to a third.
    AIR_KEEPER_TIME: f32 = 4.2;
    /// The share he loses when the ball runs out of play as he gets there.
    AIR_OUT: f32 = 0.3;
    /// Seconds before it runs out that cut that share to a third.
    AIR_OUT_TIME: f32 = 3.7;
    /// How often a ball in the air that he does not take cleanly still ends
    /// with the side that played it, when it stays in play: a loose ball is
    /// anybody's.
    SECOND_BALL: f32 = 0.46;
    /// Seconds before it runs out of play that leave a side about two
    /// thirds of that chance: one near the line goes out for them.
    SECOND_OUT_TIME: f32 = 2.0;
    /// Share of that chance gone when their keeper is there with the
    /// receiver, and the seconds behind him that ease it to a third.
    SECOND_KEEPER: f32 = 0.4;
    SECOND_KEEPER_TIME: f32 = 0.4;
    /// Nearest to goal, in metres, that the side that played it picks such
    /// a second ball up: one that drops closer is headed clear first.
    SECOND_DROP: f32 = 35.0;
    /// How closely a passer sees whether a team-mate is offside, in metres:
    /// a man this far beyond the line looks offside three times in four.
    OFFSIDE_READ: f32 = 0.4;
    /// What having the ball is worth when it is lost, as a share of what the
    /// side has in it where it is now (see `worth`). A risky pass or run
    /// that loses it costs that, as well as what the other side then has.
    /// For a pass it fades away over the middle third (see `pass_stake`).
    POSS_WORTH: f32 = 0.75;
    /// What the ball is worth to a side anywhere on the pitch: the chance
    /// that the move ends in a goal, from the expected goals of the rest of
    /// the move in 95 Premier League matches (StatsBomb open data).
    WORTH_FLOOR: f32 = 0.0079;
    /// How much that rises from the far end of the pitch to the goal.
    WORTH_UP: f32 = 0.0067;
    /// What being close to goal adds, at the goal, for a man who plays on
    /// rather than shooting: his shot is an option of its own.
    WORTH_NEAR: f32 = 0.21;
    /// Metres from goal over which that falls to about a third.
    WORTH_FADE: f32 = 10.0;
    /// Share of a spot's worth that goes when the man who gets the ball
    /// there has an opponent right on him (real matches: about a quarter).
    WORTH_PRESSED: f32 = 0.25;
    /// Metres behind the front line that the No. 10 arrives in the box when
    /// the defence has dropped deep.
    ARRIVE_AM: f32 = 3.5;
    /// The same for the midfielder who joins him there.
    ARRIVE_CM: f32 = 6.0;
    /// The same for the winger on the ball's side when the ball is central.
    ARRIVE_WINGER: f32 = 1.0;
}

pub(crate) mod injury_risk {
    crate::knobs! {
        KNOBS in "medical.match", group "medical", section "Injuries in matches";
        /// Match injury chance x (PRONE_BASE + injury proneness / 100).
        pub PRONE_BASE: f32 = 0.5;
        /// Match injury chance x (TIRED_BASE - TIRED_ENERGY x energy): tired players get hurt more.
        pub TIRED_BASE: f32 = 1.6;
        pub TIRED_ENERGY: f32 = 0.6;
    }
}

/// Debug counters for calibration; `examples/calibrate.rs` names them.
pub static TRACE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
pub static COUNTS: [std::sync::atomic::AtomicU32; 44] = [const { std::sync::atomic::AtomicU32::new(0) }; 44];
fn count(i: usize) {
    COUNTS[i].fetch_add(1, std::sync::atomic::Ordering::Relaxed);
}

#[derive(Clone)]
struct Agent {
    scan: awareness::Scan,
    team: usize,
    /// The formation slot index (0 to 10) within the team.
    k: usize,
    /// Where the slot stands in possession.
    slot: Slot,
    /// Where the slot stands out of possession.
    oop_slot: Slot,
    player: MatchPlayer,
    x: f32,
    y: f32,
    /// Match fitness (condition), MIN_ENERGY..=1.0.
    fitness: f32,
    /// Short-burst explosive energy, 0..=energy_cap(fitness).
    burst: f32,
    /// Seconds left before energy begins refilling after a sprint or explosive action.
    burst_cd: f32,
    /// True when the player's current movement plan demands sprint/burst effort.
    want_burst: bool,
    /// True when burst energy is empty and the player is pushing through on overdraft.
    overdrafting: bool,
    on_pitch: bool,
    yellow: u8,
    beaten_timer: f32,
    /// Seconds until this player may attempt another tackle.
    tackle_cd: f32,
    /// The carrier this defender is in a duel with (within reach of him),
    /// how much he misreads this duel, and since when.
    engage: Option<usize>,
    engage_err: f32,
    engage_at: f32,
    stats: Line,
    minutes_from: f32,
    minutes_to: Option<f32>,
    /// Role, duty and individual instructions for the slot.
    plan: SlotPlan,
    behaviour: Behaviour,
    /// This player's response to an individual talk, -1 to 1; fades over time.
    mood: f32,
    /// Velocity, in metres per second.
    vx: f32,
    vy: f32,
    /// The way the player faces (a unit vector).
    hx: f32,
    hy: f32,
    /// Where the player is heading and how fast he wants to get there.
    tx: f32,
    ty: f32,
    tspeed: f32,
    /// Seconds until the player can act again (after a kick, a missed
    /// tackle, a dive).
    busy: f32,
    /// Clock time from which the player responds to where the ball went.
    react_at: f32,
    /// A keeper's dive: where to, when it starts and when it is over.
    dive: Option<(f32, f32)>,
    dive_at: f32,
    dive_until: f32,
    save_style: Save,
    recover_at: f32,
    /// The player's traits, one bit each.
    traits: u32,
    /// Metres covered.
    run: f32,
    /// Attributes with live Performance Dynamics states applied (what
    /// `attr` reads); `player.attributes` already holds the states he
    /// brought into the match.
    eff: Attributes,
    /// Live states (a rush after a goal, rattled after a miss).
    live: Vec<LiveState>,
    /// A player sent off (or carried off) walks off: until this clock time
    /// he is still drawn, heading for `exit_to`.
    exit_until: f32,
    exit_to: (f32, f32),
}

fn trait_bits(p: &MatchPlayer) -> u32 {
    p.traits.iter().fold(0, |m, t| m | (1 << *t as u32))
}

/// How a player plays a slot: the role and instructions, and then his own
/// habits on top.
fn behaviour_for(player: &MatchPlayer, ip: Position, oop: Position, plan: &SlotPlan) -> Behaviour {
    use crate::model::PlayerTrait::*;
    let mut b = Behaviour::for_shape(ip, oop, plan);
    for t in &player.traits {
        match t {
            CutsInside => b.cut_inside += 0.5,
            HugsLine => {
                b.cut_inside -= 0.5;
                b.width += 0.03;
            }
            RunsWithBall => b.dribble *= 1.3,
            TriesKillerBalls => {
                b.through *= 1.3;
                b.risk *= 1.1;
            }
            PlaysShortPasses => {
                b.short *= 1.2;
                b.risk *= 0.85;
            }
            ShootsFromDistance => b.shoot *= 1.1,
            GetsForward if ip != GK => {
                b.advance += 0.03;
                b.runs += 0.3;
            }
            StaysBack => {
                b.advance -= 0.03;
                b.runs *= 0.5;
            }
            ArrivesLateInBox if ip != GK => b.runs += 0.2,
            PlaysWithBackToGoal => {
                b.target *= 1.1;
                if ip == ST {
                    b.hold_up = true;
                }
            }
            BeatsOffsideTrap if ip != GK => b.runs += 0.3,
            DivesIntoTackles => b.tackle *= 1.25,
            StaysOnFeet => b.tackle *= 0.8,
            MarksTightly => b.mark_tight = true,
            TriesTricks => b.dribble *= 1.15,
            ComesOffLine if ip == GK => b.sweep += 0.4,
            _ => {}
        }
    }
    b
}

#[derive(Clone, Default)]
struct Line {
    goals: u8,
    assists: u8,
    rating: f32,
    red: bool,
    injury_days: Option<u16>,
}

/// What a kick was meant to be.
#[derive(Debug, Clone, Copy, PartialEq)]
enum KickKind {
    Pass,
    Cross,
    Shot,
    Clear,
    /// Not a deliberate kick: a deflection, a heavy touch, a tackle, a parry.
    Touch,
}

/// An AI manager's approach to the match as it stands.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum AiStance {
    Start,
    Chase,
    AllOut,
    Push,
    Hold,
    SeeOut,
    Cruise,
}

/// An unflagged offside in the attack now going on: VAR rules out a goal
/// from it, and an assistant who held his flag calls the attack back when
/// it ends.
#[derive(Clone, Copy)]
struct Taint {
    team: usize,
    player: usize,
    spot: (f32, f32),
    /// How far offside he was, in metres.
    margin: f32,
    line_x: f32,
    pass_frame: u32,
    held: bool,
}

/// The last time the ball was played.
#[derive(Clone, Copy)]
struct Kick {
    kind: KickKind,
    kicker: usize,
    team: usize,
    from: (f32, f32),
    /// Clock time of the kick.
    at: f32,
    /// Who it was meant for.
    to: Option<usize>,
    target: (f32, f32),
    /// Teammates the assistant flags as offside if they play it, one bit each.
    offside: u32,
    /// Teammates who were offside but not flagged: missed, or (with VAR) a
    /// tight call the assistant holds his flag on.
    tight: u32,
    /// Of `tight`, the ones the assistant saw and holds his flag for.
    held: u32,
    /// Its result is already in the statistics.
    settled: bool,
    /// How it was played: 0 along the ground, 1 lofted, 2 headed.
    air: u8,
    /// Where the offside line was when it was played, in metres along the
    /// pitch, and the engine step, so a replay can draw the line.
    line_x: f32,
    step: u32,
    /// Ball was put into play directly from a throw-in (not yet touched by another player).
    from_throw: bool,
    /// Ball was played with the head (legal for a teammate keeper to handle).
    headed: bool,
}

/// A shot whose outcome is not yet known.
#[derive(Clone, Copy)]
struct LiveShot {
    shooter: usize,
    team: usize,
    xg: f32,
    minute: u16,
    stoppage: u16,
    frame: u32,
    /// Heading for the goal when struck.
    #[allow(dead_code)]
    on_target: bool,
    header: bool,
    penalty: bool,
    /// Where it was struck from, in the team's frame.
    at: (f32, f32),
    /// The set piece it came from.
    set_piece: Option<usize>,
    /// Index in `an.passes` of the key pass that created this shot, if any.
    key_pass_idx: Option<usize>,
    /// An outfield player has got something on it. It is still the
    /// shooter's if it goes in; otherwise it goes down as blocked.
    blocked: bool,
}

enum ShotEnd {
    Goal,
    Saved(usize),
    Blocked,
    /// Wide, over, against the woodwork, or it never got there.
    Off,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum RestartKind {
    KickOff,
    ThrowIn,
    ShortThrow,
    LongThrow,
    GoalKick,
    Corner,
    FreeKick,
    FreeKickShort,
    FreeKickCross,
    FreeKickShot,
    Penalty,
}

/// A goal being celebrated in the dead time before the kick-off: the scorer
/// runs off towards the corner flag and the team-mates near him join him.
#[derive(Clone, Copy)]
struct Celebration {
    team: usize,
    scorer: usize,
    spot: (f32, f32),
    until: f32,
}

/// Play has stopped and is waiting for this.
#[derive(Clone)]
struct Restart {
    kind: RestartKind,
    team: usize,
    spot: (f32, f32),
    taker: usize,
    /// It is not taken before this clock time.
    ready_at: f32,
    /// If the taker is not there by now, someone else takes it.
    deadline: f32,
    /// When the ball is put on the spot.
    ball_at: f32,
    /// On the taking side's right.
    right: bool,
    routine: Option<crate::tactics::Routine>,
    /// The teammate a short one is played to.
    option: Option<usize>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Ball {
    /// At a player's feet (or in a keeper's hands).
    Held(usize),
    /// Moving or lying free.
    Free,
    /// Out of play, waiting for a restart.
    Dead,
}

/// What a passer reads in a ball in the air (`air_ball`): the chance the
/// receiver takes it cleanly, the chance the side wins it as a second ball
/// when he does not, and the defender likeliest to stop him.
#[derive(Clone, Copy, Debug)]
struct AirBall {
    clean: f32,
    second: f32,
    rival: Option<usize>,
}

/// What a passer reads in a pass (`pass_read`): the chance the receiver has
/// it, the likeliest interceptor and, for a ball in the air, the chance the
/// side wins it as a second ball when he does not.
#[derive(Clone, Copy, Debug)]
struct PassRead {
    odds: f32,
    rival: Option<usize>,
    second: Option<f32>,
}

/// A ball arriving at a player's feet from a team-mate, as he weighs
/// playing it on first time (`first_time_look`): the chance his touch would
/// not kill it, the chance a touch that is not clean gets away from him, and
/// the seconds controlling it costs before he can play.
#[derive(Clone, Copy, Debug)]
struct FirstLook {
    miss: f32,
    loose: f32,
    wait: f32,
}

struct Engine {
    #[cfg(test)]
    movement_steps: u32,
    #[cfg(test)]
    legacy_flight: bool,
    flight_ms: Option<u8>,
    flight_samples: [Option<[i16; 3]>; 2],
    fine: Vec<i16>,
    rng: Rng,
    cond: MatchConditions,
    sheets: [TeamSheet; 2],
    agents: Vec<Agent>,
    ball: Ball,
    bx: f32,
    by: f32,
    bz: f32,
    /// The ball's velocity.
    bvx: f32,
    bvy: f32,
    bvz: f32,
    bspin: physics::Spin,
    carry: play::Carry,
    net: Option<play::NetFlight>,
    /// The last kick or touch.
    kick: Kick,
    /// Where the free ball will go, and the clock time that was worked out.
    path: Vec<PathPoint>,
    path_at: f32,
    /// The path the keepers last checked for a ball going in.
    guard_at: f32,
    /// Players going for the free ball.
    chasers: Vec<usize>,
    /// When the carrier got the ball under control.
    held_at: f32,
    /// How loose the carrier's last touch left the ball: a heavy touch he
    /// kept still sits a yard off him until he has it under control.
    touch_loose: f32,
    /// A player who takes the ball with a man on him has to turn before he can shoot.
    no_shot_until: f32,
    /// Who was closing the carrier down a moment ago: they stay on the job.
    pressers: Vec<usize>,
    /// Team-mates showing for a carrier who needs help, and where: who
    /// they show for and when the spots were last chosen.
    support: Vec<(usize, (f32, f32))>,
    support_for: Option<usize>,
    support_at: f32,
    press_picture: Option<intent::PressPicture>,
    /// The man each defender picked up at the last look, if any: he sticks
    /// with him until he is passed on.
    marking: Vec<Option<usize>>,
    /// The restart play is waiting for, and where players stand for it.
    restart: Option<Restart>,
    spots: Vec<Option<(f32, f32)>>,
    /// At a corner or a free kick into the box: the attacker each
    /// man-marker is on, so he stays with him as he moves about.
    sp_marks: Vec<Option<usize>>,
    /// The defenders standing in the wall for the restart, shoulder to shoulder.
    wall: Vec<usize>,
    /// The taker of a dead ball, whom nobody may challenge.
    guard: Option<usize>,
    /// The ball carrier has a dead ball: he must play it, not run with it.
    dead_ball: bool,
    /// The next kick is a throw.
    throw: bool,
    /// The next kick is a header.
    headed_kick: bool,
    /// Taker of the current restart who may not touch the ball again until
    /// another player has touched it (Laws 8, 13-17).
    restart_taker: Option<usize>,
    /// The next kick cannot be offside (throw-in, goal kick, corner).
    no_offside: bool,
    /// A shot on its way.
    shot: Option<LiveShot>,
    /// The keeper coming for a cross.
    claim: Option<usize>,
    /// Movement is planned again on the next step.
    plan_now: bool,
    /// The next shot is a direct free kick, or struck first time.
    shot_free_kick: bool,
    first_time: bool,
    first_time_pass: bool,
    /// Set while a player weighs playing an arriving ball first time.
    first_look: Option<FirstLook>,
    first_look_played: bool,
    /// The foot the next kick is struck with, once drawn (for the replay).
    strike_left: Option<bool>,
    last_touch: usize,
    possession_team: usize,
    decision_timer: f32,
    dribble_target: Option<(f32, f32)>,
    /// Where the carrier's first touch takes the ball while he still makes
    /// his first choice.
    settle_to: Option<(f32, f32)>,
    /// How a ball in the air travels when it is meant to come down a whole
    /// number of metres away (the index), as `pass` strikes it.
    lofts: Vec<Vec<physics::PathPoint>>,
    possession_time: [f32; 2],
    clock: f32,
    period: u8,
    period_clock: f32,
    period_length: f32,
    stoppage: f32,
    goals: [u8; 2],
    stats: [TeamStats; 2],
    events: Vec<MatchEvent>,
    frames: Vec<i16>,
    /// The ball's state in each recorded frame (see `Replay::ball_state`).
    ball_state: Vec<u8>,
    motion: Vec<u8>,
    condition: Vec<u8>,
    moves: Vec<Move>,
    scans: Vec<[u32; 3]>,
    periods: Vec<PeriodMark>,
    step: u32,
    subs_used: [u8; 2],
    last_passer: Option<usize>,
    last_pass_idx: Option<usize>,
    record: bool,
    /// Match clock when each team last won the ball, for transitions.
    won_at: [f32; 2],
    /// Where (team frame x) each team last won the ball, and when it last
    /// crossed: for how shots came about (analysis only).
    won_x: [f32; 2],
    crossed_at: [f32; 2],
    /// Effect of touchline shouts and team talks, -1 to 1; fades over time.
    mood: [f32; 2],
    /// Added aggression from shouts, -1 to 1.
    fire: [f32; 2],
    /// Concentration from shouts, 0 to 1.
    focus: [f32; 2],
    /// Match clock of each side's last touchline shout (team talks included).
    last_shout: [f32; 2],
    /// Match clock of the last goal or sending-off: a moment that makes a shout bite.
    last_big: f32,
    /// A human manages this side: no automatic substitutions for fatigue.
    manual: [bool; 2],
    /// Commentary notes (fouls, set pieces), kept only for live matches.
    notes: Vec<Note>,
    keep_notes: bool,
    /// Something a human manager should see before play goes on.
    halt: Option<Incident>,
    /// Injured players on a human-managed side, waiting for the manager's
    /// decision, with the clock time at which the assistant replaces them if
    /// the manager does nothing.
    pending_injury: Vec<(usize, f32)>,
    /// A human-managed side lost its keeper: the clock time at which the
    /// assistant sorts out a new one if the manager has not.
    pending_keeper: [Option<f32>; 2],
    /// An offside nobody has given yet, in the attack going on now.
    taint: Option<Taint>,
    /// How far offside each unflagged player was when the ball was last
    /// played, in metres.
    tight_margin: [f32; 32],
    /// The set piece being delivered, for the aerial duel when it lands.
    set_piece: Option<SetPiece>,
    /// Active one-two / third-man sequence: `(original_passer, receiver, expires_at)`.
    one_two: Option<(usize, usize, f32)>,
    /// Recent risky short pass under heavy pressure: `(passer, receiver, expires_at)`.
    last_hospital: Option<(usize, usize, f32)>,
    /// Match clock of each team's last keeper save, for double-save detection.
    last_save_at: [f32; 2],
    /// Taker index if a Panenka penalty is currently in flight.
    pending_panenka: Option<usize>,
    /// Taker index if an intentional Olympic corner is currently in flight.
    pending_olympic: Option<usize>,
    /// Cooldown timestamp for non-rare flavour move notes so commentary stays crisp.
    last_flavour_note: f32,
    /// The next decision of the keeper holding the ball is a goal kick.
    goal_kick: bool,
    /// AI managers' in-match changes already made, per side.
    /// What each AI manager last set his side to do, and from what.
    ai_stance: [(AiStance, i8, bool); 2],
    ai_base: [Option<crate::tactics::Instructions>; 2],
    ai_def_sub_done: [bool; 2],
    /// Substitutes being got ready: warming up, and the word they had
    /// before going on. A human manager's commands fill it, and a computer
    /// manager warms up the men he may bring on.
    bench_prep: Vec<SubPrep>,
    /// The goal being celebrated, until the players go back for the kick-off.
    celebration: Option<Celebration>,
    /// Records for tactical analysis.
    an: MatchAnalysis,
    /// The set piece being played out, for its record: index and clock.
    sp_record: Option<(usize, f32)>,
    /// The next shot is a header.
    shot_header: bool,
    /// A third-man runner per side, and the clock when the run ends.
    runner: [Option<(usize, f32)>; 2],
    /// The full-back of the side with the ball who is running past the man
    /// on it, and where to.
    overlap: Option<(usize, (f32, f32))>,
    /// When the ball carrier received the ball, and whether the pass went backwards.
    received_at: f32,
    received_back: bool,
    received_weak: bool,
    received_slow: bool,
    /// The last pass went square across the pitch.
    received_sideways: bool,
    /// The last pass went to a full-back.
    received_by_full_back: bool,
    /// Match plan rules active now, per side.
    plan_active: [Vec<bool>; 2],
    /// Rules that do not revert and have fired.
    plan_fired: [Vec<bool>; 2],
    /// The instructions (and formation) from before each active rule.
    plan_saved: [Vec<Option<(Instructions, Option<String>)>>; 2],
    /// Each player's roles from before a rule switched to a saved tactic.
    plan_roles: [Vec<Option<Vec<(usize, SlotPlan)>>>; 2],
    /// Planned substitutions dealt with.
    plan_subs_done: [Vec<bool>; 2],
    /// Instructions at kick-off, to go back to.
    start_instr: [Instructions; 2],
    /// An AI side has made its attacking substitution.
    ai_sub_done: [bool; 2],
    /// When each computer manager last changed a tired player, in seconds.
    ai_tired_sub_at: [f32; 2],
    /// Performance Dynamics states that started and ended.
    pds_marks: Vec<PdsMark>,
    /// Each side's instructions in the build-up, progression and final
    /// third, when it has phase setups, and the instructions they came from.
    phased: [Option<Box<([Instructions; 3], Instructions)>>; 2],
    /// Clock time of each AI side's last live tactical read.
    ai_last_read: [f32; 2],
    /// Current AI mid-match Plan B formation mode: 0 = base, 1 = chasing, -1 = locking down.
    ai_plan_b_mode: [i8; 2],
    /// Opposing danger man currently singled out by an AI side's live read.
    ai_marked: [Option<Id>; 2],
    /// Players who clashed on the touchline after an early substitution.
    sub_clashes: Vec<Id>,
}

/// A set piece in flight: who attacks it and how it is defended.
#[derive(Clone, Copy)]
struct SetPiece {
    team: usize,
    kind: RoutineKind,
    right: bool,
    delivery: Delivery,
}

/// Simulates a match and records a replay.
pub fn simulate(home: &TeamSheet, away: &TeamSheet, cond: &MatchConditions) -> MatchOutcome {
    simulate_with(home, away, cond, true)
}

/// Simulates a match; `record` controls whether a replay is kept.
pub fn simulate_with(home: &TeamSheet, away: &TeamSheet, cond: &MatchConditions, record: bool) -> MatchOutcome {
    simulate_managed(home, away, cond, record, [false; 2])
}

/// Simulates a match where `manual` sides are run by a human who made no
/// changes: exactly what watching it live without touching anything gives.
pub fn simulate_managed(home: &TeamSheet, away: &TeamSheet, cond: &MatchConditions, record: bool, manual: [bool; 2]) -> MatchOutcome {
    let mut e = Engine::new(home.clone(), away.clone(), cond.clone(), record);
    e.manual = manual;
    // A recorded match keeps its commentary notes too, so it can be saved.
    e.keep_notes = record;
    e.run();
    e.finish()
}

/// How well a typical top-flight defender reads a pass, as a passer
/// assumes when he weighs whether it will be cut out.
const TYPICAL_READ: f32 = 0.71;

fn clamp01(v: f32) -> f32 {
    v.clamp(0.0, 1.0)
}

fn dist(a: (f32, f32), b: (f32, f32)) -> f32 {
    ((a.0 - b.0).powi(2) + (a.1 - b.1).powi(2)).sqrt()
}

/// Distance from point `p` to segment `a`-`b`, and how far along it (0 to 1).
fn segment_distance(p: (f32, f32), a: (f32, f32), b: (f32, f32)) -> (f32, f32) {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let len2 = dx * dx + dy * dy;
    if len2 < 1e-6 {
        return (dist(p, a), 0.0);
    }
    let t = (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / len2).clamp(0.0, 1.0);
    (dist(p, (a.0 + t * dx, a.1 + t * dy)), t)
}

fn plan_at(sheet: &TeamSheet, k: usize) -> SlotPlan {
    let pos = sheet.slots[k].position;
    match sheet.plans.get(k) {
        Some(p) if sheet.plans.len() == sheet.slots.len() => p.valid_for_shape(pos, sheet.oop_slot(k).position),
        _ => SlotPlan::default_for(pos),
    }
}

impl Engine {
    fn new(home: TeamSheet, away: TeamSheet, cond: MatchConditions, record: bool) -> Self {
        let mut agents = Vec::with_capacity(22);
        for (team, sheet) in [&home, &away].iter().enumerate() {
            for (k, (slot, player)) in sheet.slots.iter().zip(&sheet.starters).enumerate() {
                let plan = plan_at(sheet, k);
                let oop_slot = sheet.oop_slot(k);
                let behaviour = behaviour_for(player, slot.position, oop_slot.position, &plan);
                let fit = player.condition.clamp(0.3, 1.0);
                agents.push(Agent {
                    scan: Default::default(),
                    plan,
                    behaviour,
                    team,
                    k,
                    slot: *slot,
                    oop_slot,
                    player: player.clone(),
                    x: 0.0,
                    y: 0.0,
                    fitness: fit,
                    burst: energy_cap(fit),
                    burst_cd: 0.0,
                    want_burst: false,
                    overdrafting: false,
                    on_pitch: true,
                    yellow: 0,
                    beaten_timer: 0.0,
                    tackle_cd: 0.0,
                    engage: None,
                    engage_err: 0.0,
                    engage_at: 0.0,
                    stats: Line { rating: 6.0, ..Line::default() },
                    minutes_from: 0.0,
                    minutes_to: None,
                    mood: 0.0,
                    vx: 0.0,
                    vy: 0.0,
                    hx: if team == 0 { 1.0 } else { -1.0 },
                    hy: 0.0,
                    tx: 0.0,
                    ty: 0.0,
                    tspeed: 0.0,
                    busy: 0.0,
                    react_at: 0.0,
                    dive: None,
                    dive_at: 0.0,
                    dive_until: 0.0,
                    save_style: Save::Set,
                    recover_at: 0.0,
                    traits: trait_bits(player),
                    run: 0.0,
                    eff: player.attributes.clone(),
                    live: Vec::new(),
                    exit_until: 0.0,
                    exit_to: (0.0, 0.0),
                });
            }
            // A side short of eleven (should not happen) simply plays short.
        }
        let seed = cond.seed;
        let (l, w) = (cond.pitch_length, cond.pitch_width);
        let mut e = Engine {
            rng: Rng::new(seed),
            cond,
            sheets: [home, away],
            agents,
            ball: Ball::Dead,
            bx: l / 2.0,
            by: w / 2.0,
            bz: 0.0,
            bvx: 0.0,
            bvy: 0.0,
            bvz: 0.0,
            bspin: Default::default(),
            carry: Default::default(),
            net: None,
            kick: Kick {
                kind: KickKind::Touch,
                kicker: 0,
                team: 0,
                from: (l / 2.0, w / 2.0),
                at: -10.0,
                to: None,
                target: (l / 2.0, w / 2.0),
                offside: 0,
                tight: 0,
                held: 0,
                settled: true,
                air: 0,
                line_x: l / 2.0,
                step: 0,
                from_throw: false,
                headed: false,
            },
            path: Vec::new(),
            path_at: 0.0,
            guard_at: -1.0,
            chasers: Vec::new(),
            held_at: 0.0,
            touch_loose: 0.0,
            no_shot_until: 0.0,
            pressers: Vec::new(),
            support: Vec::new(),
            support_for: None,
            support_at: -10.0,
            press_picture: None,
            marking: Vec::new(),
            restart: None,
            spots: Vec::new(),
            sp_marks: Vec::new(),
            wall: Vec::new(),
            guard: None,
            dead_ball: false,
            throw: false,
            headed_kick: false,
            restart_taker: None,
            no_offside: false,
            shot: None,
            claim: None,
            plan_now: true,
            shot_free_kick: false,
            first_time: false,
            first_time_pass: false,
            first_look: None,
            first_look_played: false,
            strike_left: None,
            last_touch: 0,
            possession_team: 0,
            decision_timer: 0.0,
            dribble_target: None,
            settle_to: None,
            lofts: Vec::new(),
            possession_time: [0.0; 2],
            clock: 0.0,
            period: 1,
            period_clock: 0.0,
            #[cfg(test)]
            movement_steps: MOVEMENT_STEPS,
            #[cfg(test)]
            legacy_flight: false,
            flight_ms: None,
            flight_samples: [None; 2],
            fine: Vec::new(),
            period_length: HALF_SECONDS,
            stoppage: 0.0,
            goals: [0; 2],
            stats: [TeamStats::default(), TeamStats::default()],
            events: Vec::new(),
            frames: Vec::new(),
            ball_state: Vec::new(),
            motion: Vec::new(),
            condition: Vec::new(),
            moves: Vec::new(),
            scans: Vec::new(),
            periods: Vec::new(),
            step: 0,
            subs_used: [0; 2],
            last_passer: None,
            last_pass_idx: None,
            record,
            won_at: [-100.0; 2],
            won_x: [0.0; 2],
            crossed_at: [-100.0; 2],
            mood: [0.0; 2],
            fire: [0.0; 2],
            focus: [0.0; 2],
            last_shout: [-1.0e9; 2],
            last_big: -1.0e9,
            manual: [false; 2],
            notes: Vec::new(),
            keep_notes: false,
            halt: None,
            pending_injury: Vec::new(),
            pending_keeper: [None; 2],
            taint: None,
            tight_margin: [0.0; 32],
            set_piece: None,
            one_two: None,
            last_hospital: None,
            last_save_at: [-100.0; 2],
            pending_panenka: None,
            pending_olympic: None,
            last_flavour_note: -100.0,
            goal_kick: false,
            ai_stance: [(AiStance::Start, 0, false); 2],
            ai_base: [None, None],
            ai_def_sub_done: [false; 2],
            bench_prep: Vec::new(),
            celebration: None,
            an: MatchAnalysis::new(),
            sp_record: None,
            shot_header: false,
            runner: [None; 2],
            overlap: None,
            received_at: -100.0,
            received_back: false,
            received_weak: false,
            received_slow: false,
            received_sideways: false,
            received_by_full_back: false,
            plan_active: [Vec::new(), Vec::new()],
            plan_fired: [Vec::new(), Vec::new()],
            plan_saved: [Vec::new(), Vec::new()],
            plan_roles: [Vec::new(), Vec::new()],
            plan_subs_done: [Vec::new(), Vec::new()],
            start_instr: [Instructions::default(), Instructions::default()],
            ai_sub_done: [false; 2],
            ai_tired_sub_at: [f32::NEG_INFINITY; 2],
            pds_marks: Vec::new(),
            phased: [None, None],
            ai_last_read: [0.0; 2],
            ai_plan_b_mode: [0; 2],
            ai_marked: [None, None],
            sub_clashes: Vec::new(),
        };
        for t in 0..2 {
            let (r, s) = (e.sheets[t].match_plan.rules.len(), e.sheets[t].match_plan.subs.len());
            e.plan_active[t] = vec![false; r];
            e.plan_fired[t] = vec![false; r];
            e.plan_saved[t] = vec![None; r];
            e.plan_roles[t] = vec![None; r];
            e.plan_subs_done[t] = vec![false; s];
            e.start_instr[t] = e.sheets[t].instructions.clone();
        }
        e.refresh_phases();
        e.plan_lofts();
        e.stoppage = e.rng.range_i64(1, 4) as f32 * 60.0;
        e.kickoff(0);
        e.push_event(2, EventKind::Kickoff);
        e.pds_kickoff();
        e
    }

    // ----- geometry helpers -------------------------------------------------

    /// How deep a midfielder dropping in to build can stand, as a fraction
    /// of the pitch from his own goal line: outside the box and a short
    /// pass in front of his keeper, so he takes the ball off him instead of
    /// standing on him. With the keeper stepping up to build (10.5 m out,
    /// as in `shape_target`) that is about 19 m.
    pub(super) fn drop_floor(&self, team: usize) -> f32 {
        let l = self.length().max(1.0);
        let ball_frac = self.to_frac(team, self.bx);
        let keeper = if self.instr(team).advanced.keeper_in_build_up && ball_frac < 0.4 { 10.5 } else { 4.0 };
        (16.5 / l).max((keeper + 8.5) / l)
    }

    /// How far a team-mate receiving at `at` can carry the ball on before
    /// he is met: the open grass ahead of him, and the time between the ball
    /// reaching him (a pass of `d` metres, then his touch) and the nearest
    /// opponent getting there. Holding on is valued the same way, from the
    /// grass ahead of the carrier (`HOLD_DRIFT`). Also return the
    /// time after control available to turn and find another pass.
    fn receive_drift(&self, team: usize, at: (f32, f32), arrival: f32) -> (f32, f32) {
        let fwd = if team == 0 { 1.0 } else { -1.0 };
        let ahead = (at.0 + fwd * 16.0, at.1);
        let mut room = 16.0f32;
        let mut first = f32::MAX;
        for o in self.on_pitch(1 - team) {
            let op = self.pos(o);
            let (lane, t) = segment_distance(op, at, ahead);
            if lane < 3.2 && t > 0.0 {
                room = room.min(t * 16.0);
            }
            if self.agents[o].slot.position != GK {
                first = first.min(self.reach_time(o, at, 1.0));
            }
        }
        let free = (first - arrival - RECEIVE_CONTROL()).max(0.0);
        ((room - 4.0).min(CARRY_PACE() * free).min(RECEIVE_DRIFT()).max(0.0), free)
    }

    fn length(&self) -> f32 {
        self.cond.pitch_length
    }

    fn width(&self) -> f32 {
        self.cond.pitch_width
    }

    /// x of the goal a team attacks.
    fn attack_goal_x(&self, team: usize) -> f32 {
        if team == 0 {
            self.length()
        } else {
            0.0
        }
    }

    /// Converts a team-relative fraction (0 own goal, 1 opponent goal) to metres.
    fn to_x(&self, team: usize, frac: f32) -> f32 {
        if team == 0 {
            frac * self.length()
        } else {
            (1.0 - frac) * self.length()
        }
    }

    /// Converts metres to a team-relative fraction.
    fn to_frac(&self, team: usize, x: f32) -> f32 {
        let f = x / self.length();
        if team == 0 {
            f
        } else {
            1.0 - f
        }
    }

    /// Converts a y in metres to a team-relative fraction (0 = its left).
    fn y_frac(&self, team: usize, y: f32) -> f32 {
        let f = y / self.width();
        if team == 0 {
            f
        } else {
            1.0 - f
        }
    }

    fn y_for(&self, team: usize, frac: f32) -> f32 {
        // Team 1 attacks the other way, so its left is the other touchline.
        if team == 0 {
            frac * self.width()
        } else {
            (1.0 - frac) * self.width()
        }
    }

    fn goal_centre(&self, team: usize) -> (f32, f32) {
        (self.attack_goal_x(team), self.width() / 2.0)
    }

    fn pos(&self, i: usize) -> (f32, f32) {
        (self.agents[i].x, self.agents[i].y)
    }

    fn ball_pos(&self) -> (f32, f32) {
        (self.bx, self.by)
    }

    // ----- attributes -------------------------------------------------------

    /// An attribute as 0 to 1 (above 1 when Performance Dynamics states
    /// lift it past 100), scaled by match fitness and home advantage. Determined
    /// players lose less to tiredness.
    fn attr(&self, i: usize, f: impl Fn(&Attributes) -> u8) -> f32 {
        let a = &self.agents[i];
        let base = f32::from(f(&a.eff)) / 100.0;
        let det = if a.eff.determination == 0 { 0.5 } else { f32::from(a.eff.determination.min(130)) / 100.0 };
        let soften = (1.0 - crate::pds::tuning::live::DETERMINATION_SOFTEN() * (det - 0.5) * 2.0).clamp(0.5, 1.3);
        let fatigue = 1.0 - FATIGUE_LOSS() * tiredness(a.fitness) / 0.3 * soften;
        let home = if a.team == 0 && self.cond.home_advantage { HOME_ADVANTAGE() } else { 1.0 };
        let mood = self.mood[a.team] + a.mood;
        if mood != 0.0 {
            return base * fatigue * home * (1.0 + MOOD_EFFECT() * mood);
        }
        base * fatigue * home
    }

    /// Natural fitness on a 0..1.3 scale (falls back to stamina for old saves without it).
    fn natural_fitness(a: &Agent) -> f32 {
        let raw = if a.eff.natural_fitness > 0 { a.eff.natural_fitness } else { a.eff.stamina.max(50) };
        (f32::from(raw) / 100.0).min(1.3)
    }

    /// Player's active energy effort setting: -1 conserve, 0 automatic, +1 push hard / all-out.
    /// Individual player instruction overrides the team-wide effort lever.
    pub(super) fn effort_mode(&self, i: usize) -> i8 {
        let ind = self.agents[i].behaviour.effort;
        if ind != 0 {
            return ind.signum();
        }
        match self.instr(self.agents[i].team).advanced.energy_effort {
            Amount::Less => -1,
            Amount::Standard => 0,
            Amount::More => 1,
        }
    }

    /// Effective short-burst energy power (0 to 1) driving explosive physical output.
    /// When energy is empty and overdrafting is active, determined players retain
    /// part of their explosive output at heavy fitness and injury cost.
    pub(super) fn energy_power(&self, i: usize) -> f32 {
        let a = &self.agents[i];
        let raw = (0.35 * a.burst + 0.65 * (a.burst / 0.45).min(1.0)).clamp(0.0, 1.0);
        if a.overdrafting && energy::OVERDRAFT() > 0.0 {
            let det = if a.eff.determination == 0 { 0.5 } else { f32::from(a.eff.determination.min(130)) / 100.0 };
            let det_scale = (0.85 + 0.3 * det).clamp(0.85, 1.15);
            let od = (energy::OVERDRAFT() * energy::OVERDRAFT_POWER_KEEP() * det_scale).clamp(0.0, 1.0);
            raw.max(od)
        } else {
            raw
        }
    }

    /// Multiplier for explosive movement attributes (pace, acceleration, agility).
    pub(super) fn energy_move_mult(&self, i: usize) -> f32 {
        let impact = energy::MOVEMENT_IMPACT();
        let boost = energy::BURST_BOOST();
        if impact <= 0.0 && boost <= 0.0 {
            return 1.0;
        }
        let p = self.energy_power(i);
        (1.0 - impact + (impact + boost) * p).max(0.4)
    }

    /// Multiplier for non-movement physical attributes (strength, jumping, balance, shot power, keeper dives).
    pub(super) fn energy_phys_mult(&self, i: usize) -> f32 {
        let impact = energy::PHYSICAL_IMPACT();
        if impact <= 0.0 {
            return 1.0;
        }
        let boost = energy::BURST_BOOST();
        let p = self.energy_power(i);
        (1.0 - impact + (impact + boost) * p).max(0.4)
    }

    /// Explosive movement attribute (acceleration, agility) scaled by burst energy.
    pub(super) fn move_attr(&self, i: usize, f: impl Fn(&Attributes) -> u8) -> f32 {
        self.attr(i, f) * self.energy_move_mult(i) * self.phys_fatigue(i)
    }

    /// The extra toll tiredness takes on physical attributes.
    fn phys_fatigue(&self, i: usize) -> f32 {
        1.0 - PHYS_FATIGUE() * tiredness(self.agents[i].fitness) / 0.3
    }

    /// Explosive physical contest attribute (strength, jumping, balance) scaled by burst energy.
    pub(super) fn phys_attr(&self, i: usize, f: impl Fn(&Attributes) -> u8) -> f32 {
        self.attr(i, f) * self.energy_phys_mult(i) * self.phys_fatigue(i)
    }

    /// Spends a discrete chunk of short-burst energy on an explosive action
    /// (tackle lunge, aerial leap, power shot, keeper dive). Stamina resists
    /// the drain; emptying the bar spills into match fitness when overdrafting.
    pub(super) fn spend_action_energy(&mut self, i: usize, scale: f32) {
        if !self.agents[i].on_pitch || energy::DRAIN_ACTION() <= 0.0 {
            return;
        }
        let effort = self.effort_mode(i);
        let stamina = (f32::from(self.agents[i].eff.stamina) / 100.0).min(1.3);
        let stam_mult = (energy::STAMINA_DRAIN_BASE() - energy::STAMINA_DRAIN_CUT() * stamina).clamp(0.4, 1.8);
        let cost = energy::DRAIN_ACTION() * scale * stam_mult;
        let nf = Self::natural_fitness(&self.agents[i]);
        let cd = (energy::REFILL_DELAY() * (1.3 - 0.6 * nf)).clamp(0.0, 6.0);
        let a = &mut self.agents[i];
        if a.burst >= cost {
            a.burst -= cost;
        } else {
            let shortfall = cost - a.burst;
            a.burst = 0.0;
            if energy::OVERDRAFT() > 0.0 && effort >= 0 {
                a.overdrafting = true;
                a.fitness = (a.fitness - shortfall * 0.12 * energy::OVERDRAFT() * energy::OVERDRAFT_FITNESS_MULT()).max(MIN_ENERGY());
            }
        }
        a.burst_cd = a.burst_cd.max(cd);
    }

    fn beh(&self, i: usize) -> &Behaviour {
        &self.agents[i].behaviour
    }

    /// Seconds since `team` last won the ball (large when it never has).
    fn since_won(&self, team: usize) -> f32 {
        self.clock - self.won_at[team]
    }

    /// True for a few seconds after `team` won the ball back.
    fn just_won(&self, team: usize) -> bool {
        self.possession_team == team && self.since_won(team) < 6.0
    }

    /// True for a few seconds after `team` lost the ball.
    fn just_lost(&self, team: usize) -> bool {
        self.possession_team != team && self.since_won(1 - team) < 5.0
    }

    fn instr(&self, team: usize) -> &Instructions {
        // With the ball, a side with phase setups plays the instructions of
        // the phase the ball is in.
        if let Some(ph) = &self.phased[team] {
            if self.possession_team == team {
                let p = crate::tactics::AttackPhase::at(self.to_frac(team, self.bx));
                return &ph.0[p.index()];
            }
        }
        &self.sheets[team].instructions
    }

    /// Works the phase instructions out again when a side's instructions
    /// changed (a shout, a plan rule, the manager).
    fn refresh_phases(&mut self) {
        for t in 0..2 {
            let ins = &self.sheets[t].instructions;
            if ins.phases.is_empty() {
                self.phased[t] = None;
                continue;
            }
            if self.phased[t].as_ref().is_some_and(|p| p.1 == *ins) {
                continue;
            }
            let all = crate::tactics::AttackPhase::ALL.map(|p| ins.in_phase(p));
            self.phased[t] = Some(Box::new((all, ins.clone())));
        }
    }

    /// Seconds after losing the ball during which a side counter-presses.
    fn counter_press_window(&self, team: usize) -> f32 {
        match self.instr(team).advanced.counter_press_secs {
            0 => 5.0,
            s => f32::from(s),
        }
    }

    /// How strongly time wasting slows restarts and decisions.
    fn waste(&self, team: usize) -> f32 {
        match self.instr(team).advanced.waste_level {
            Amount::Less => 0.5,
            Amount::Standard => 1.0,
            Amount::More => 2.0,
        }
    }

    /// Team-frame coordinates of a point (x towards the opponent's goal).
    fn frame(&self, team: usize, p: (f32, f32)) -> (f32, f32) {
        (self.to_frac(team, p.0), self.y_frac(team, p.1))
    }

    /// The minute for analysis records.
    fn minute_now(&self) -> u16 {
        let (m, s) = self.minute();
        m + s
    }

    fn record_action(&mut self, i: usize, kind: ActionKind) {
        let team = self.agents[i].team;
        let (x, y) = self.frame(team, self.pos(i));
        let player = self.agents[i].player.id;
        let minute = self.minute_now();
        self.an.actions.push(ActionRecord { team: team as u8, player, minute, x, y, kind });
        let pa = self.an.player(player, team as u8);
        match kind {
            ActionKind::Tackle => {
                pa.tackles += 1;
                pa.poss_won += 1;
            }
            ActionKind::Interception => {
                pa.interceptions += 1;
                pa.poss_won += 1;
            }
            ActionKind::Foul => pa.fouls += 1,
            ActionKind::Clearance => pa.clearances += 1,
            ActionKind::Recovery => {
                pa.recoveries += 1;
                pa.poss_won += 1;
            }
        }
    }

    pub(super) fn record_touch(&mut self, i: usize) {
        let team = self.agents[i].team;
        let pos = self.pos(i);
        let (x, y) = self.frame(team, pos);
        let in_box = self.in_box(1 - team, pos);
        let player = self.agents[i].player.id;
        let minute = self.minute_now();
        {
            let pa = self.an.player(player, team as u8);
            pa.touches += 1;
            if in_box {
                pa.touches_in_box += 1;
            }
        }
        self.an.touches.push(TouchRecord { team: team as u8, player, minute, x, y, in_box });
    }

    /// Starts the record of a set piece.
    fn record_set_piece(&mut self, team: usize, kind: RoutineKind, routine: Option<String>) {
        self.an.set_pieces.push(SetPieceRecord { team: team as u8, kind, routine, shot: false, goal: false, xg: 0.0 });
        self.sp_record = Some((self.an.set_pieces.len() - 1, self.clock));
    }

    /// How faithfully a player follows instructions, 0 to 1 (1 when unknown).
    fn discipline(&self, i: usize) -> f32 {
        match self.agents[i].player.discipline {
            0 => 1.0,
            d => f32::from(d) / 100.0,
        }
    }

    fn weather_pass_penalty(&self, long: bool) -> f32 {
        let weather = match self.cond.weather {
            Weather::Rain => RAIN_PASS(),
            Weather::Wind if long => WIND_LONG_PASS(),
            Weather::Wind => WIND_PASS(),
            Weather::Snow => SNOW_PASS(),
            _ => 0.0,
        };
        weather + PITCH_PASS() * self.pitch_gap()
    }

    /// How far the pitch is below a good one, per 100 points: 0 on a good
    /// pitch, up to 0.75 on a bog, and a little below 0 on a perfect one.
    pub(super) fn pitch_gap(&self) -> f32 {
        (f32::from(crate::matchsim::NEUTRAL_PITCH) - f32::from(self.cond.pitch.min(100))) / 100.0
    }

    /// The referee has a personality (not the neutral referee of old tools and saves).
    pub(super) fn referee_has_style(&self) -> bool {
        // Video review is the competition's, not the referee's way of working.
        crate::matchsim::RefereeStyle { var: 0, ..self.cond.referee } != crate::matchsim::RefereeStyle::default()
    }

    fn max_speed(&self, i: usize) -> f32 {
        let pace = self.attr(i, |a| a.pace);
        let snow = if self.cond.weather == Weather::Snow { SNOW_SPEED() } else { 1.0 };
        let legs = SPEED_TIRED() + SPEED_ENERGY() * (1.0 - tiredness(self.agents[i].fitness));
        (SPEED_BASE() + SPEED_PACE() * pace) * legs * self.energy_move_mult(i) * snow
    }

    // ----- events -----------------------------------------------------------

    fn minute(&self) -> (u16, u16) {
        let base = match self.period {
            1 => 0.0,
            2 => 45.0,
            3 => 90.0,
            _ => 105.0,
        };
        let elapsed = self.period_clock / 60.0;
        let length = self.period_length / 60.0;
        if elapsed >= length {
            ((base + length) as u16, (elapsed - length) as u16 + 1)
        } else {
            ((base + elapsed) as u16 + 1, 0)
        }
    }

    fn push_event(&mut self, team: u8, kind: EventKind) {
        let (minute, stoppage) = self.minute();
        let frame = if self.record { self.step / FRAME_EVERY } else { 0 };
        self.events.push(MatchEvent { minute, stoppage, team, frame, kind });
    }

    fn push_note(&mut self, team: usize, kind: NoteKind) {
        if !self.keep_notes {
            return;
        }
        let (minute, stoppage) = self.minute();
        let frame = if self.record { self.step / FRAME_EVERY } else { 0 };
        self.notes.push(Note { minute, stoppage, team: team as u8, frame, kind });
    }

    // ----- set pieces -------------------------------------------------------

    /// The side's players on the pitch, without allocating: the engine
    /// asks this thousands of times a match.
    fn on_pitch(&self, team: usize) -> Roster {
        let mut r = Roster { ids: [0; 11], len: 0 };
        for (i, a) in self.agents.iter().enumerate().take(22) {
            if a.team == team && a.on_pitch && r.len < 11 {
                r.ids[r.len] = i;
                r.len += 1;
            }
        }
        r
    }

    fn keeper(&self, team: usize) -> Option<usize> {
        self.on_pitch(team).into_iter().find(|&i| self.agents[i].slot.position == GK)
    }

    fn nearest(&self, team: usize, p: (f32, f32), except: Option<usize>) -> Option<usize> {
        self.on_pitch(team).into_iter().filter(|&i| Some(i) != except).min_by(|&a, &b| dist(self.pos(a), p).total_cmp(&dist(self.pos(b), p)))
    }

    // ----- main loop --------------------------------------------------------

    fn run(&mut self) {
        self.mark_period();
        loop {
            self.tick();
            if self.time_up() && !self.end_period() {
                break;
            }
        }
    }

    /// The period has run its time, no shot is on its way, and no penalty is waiting to be taken.
    fn time_up(&self) -> bool {
        self.period_clock >= self.period_length + self.stoppage
            && self.shot.is_none()
            && !self.restart.as_ref().is_some_and(|r| r.kind == RestartKind::Penalty)
    }

    /// Ends the current period; returns false when the match is over.
    fn end_period(&mut self) -> bool {
        match self.period {
            1 => {
                self.push_event(2, EventKind::HalfTime);
                self.bench_talk();
                self.period = 2;
                self.start_period(HALF_SECONDS, 1);
                true
            }
            2 | 4 if self.cond.knockout && self.cond.tie_level(self.goals[0], self.goals[1]) && self.period == 2 => {
                self.push_event(2, EventKind::ExtraTime);
                self.period = 3;
                self.start_period(EXTRA_HALF_SECONDS, 0);
                true
            }
            3 => {
                self.period = 4;
                self.start_period(EXTRA_HALF_SECONDS, 1);
                true
            }
            _ => {
                self.push_event(2, EventKind::FullTime);
                false
            }
        }
    }

    fn start_period(&mut self, length: f32, kicking_team: usize) {
        self.period_clock = 0.0;
        self.period_length = length;
        self.stoppage = self.rng.range_i64(if length > HALF_SECONDS - 1.0 { 1 } else { 0 }, if length > 1000.0 { 5 } else { 2 }) as f32 * 60.0;
        for a in &mut self.agents {
            a.fitness = (a.fitness + BREAK_RECOVERY()).min(1.0);
            a.burst = energy_cap(a.fitness);
            a.burst_cd = 0.0;
            a.want_burst = false;
            a.overdrafting = false;
        }
        self.kickoff(kicking_team);
        self.mark_period();
    }

    /// Notes where a period starts in the replay, so a viewer can show the clock.
    fn mark_period(&mut self) {
        if self.record {
            let (base, _) = self.minute();
            self.periods.push(PeriodMark {
                frame: (self.step / FRAME_EVERY),
                start_minute: base.saturating_sub(1),
                length_minutes: (self.period_length / 60.0) as u16,
            });
        }
    }

    // ----- ball ---------------------------------------------------------------

    /// Where a delivery is aimed, in pitch coordinates.
    fn delivery_point(&mut self, team: usize, delivery: Delivery, from_y: f32) -> (f32, f32) {
        let goal = self.goal_centre(team);
        let inward = if team == 0 { -1.0 } else { 1.0 };
        let side = if from_y >= goal.1 { 1.0 } else { -1.0 };
        let jitter = |e: &mut Self, sd: f64| e.rng.normal(0.0, sd) as f32;
        match delivery {
            Delivery::NearPost => (goal.0 + inward * 5.5, goal.1 + side * 3.0 + jitter(self, 1.5)),
            Delivery::FarPost => (goal.0 + inward * 7.0, goal.1 - side * 4.0 + jitter(self, 1.5)),
            Delivery::Centre => (goal.0 + inward * 10.0, goal.1 + jitter(self, 2.0)),
            Delivery::Mixed | Delivery::Short => (goal.0 + inward * 8.0, goal.1 + jitter(self, 4.0)),
        }
    }

    // ----- the ball carrier ---------------------------------------------------

    /// Threat of having the ball at a point, for a team: rises sharply near goal.
    fn threat(&self, team: usize, p: (f32, f32)) -> f32 {
        let d = dist(p, self.goal_centre(team));
        // Away from goal the worth of the ball still rises the further up
        // it is: expected-threat grids built from real matches (Karun
        // Singh's xT) double from a side's own box to halfway, about 0.006
        // to 0.013. A flat floor there left a back pair nothing to gain by
        // moving it on, so they could swap it for minutes. Near goal the
        // curve is as before.
        let up = (1.0 - d / 105.0).clamp(0.0, 1.0);
        let floor = 0.006 + 0.012 * up;
        floor + 0.32 * (-d / 13.0).exp()
    }

    /// What a side has in the ball at a point: the chance that the move ends
    /// in a goal if the man there plays on. `threat` is how dangerous the
    /// spot looks to the side defending it. Outside the box it is several
    /// times higher than what real moves from there bring, so the side in
    /// possession does not use it: a man on the edge of the box would keep
    /// the ball there rather than risk it.
    fn worth(&self, team: usize, p: (f32, f32)) -> f32 {
        let d = dist(p, self.goal_centre(team));
        WORTH_FLOOR() + WORTH_UP() * (1.0 - d / 105.0).clamp(0.0, 1.0) + WORTH_NEAR() * (-d / WORTH_FADE()).exp()
    }

    /// The share of what the side has in the ball that a lost pass costs on
    /// top of what the other side then has. In real matches a pass lost in
    /// a side's own third costs it more than it makes back. From the final
    /// third on it is the other way round: the ball is far from the side's
    /// own goal, and is often won back there.
    fn pass_stake(&self, frac: f32) -> f32 {
        POSS_WORTH() * ((2.0 / 3.0 - frac) * 3.0).clamp(0.0, 1.0)
    }

    fn pressure(&self, i: usize, radius: f32) -> f32 {
        let team = self.agents[i].team;
        let p = self.pos(i);
        self.on_pitch(1 - team)
            .into_iter()
            .map(|o| {
                let d = dist(self.pos(o), p);
                if d < radius {
                    1.0 - d / radius
                } else {
                    0.0
                }
            })
            .sum()
    }

    /// The weight of `team`'s opponents within `radius` of a spot, as
    /// `pressure` reads it for a player standing there.
    fn pressure_at(&self, team: usize, p: (f32, f32), radius: f32) -> f32 {
        self.on_pitch(1 - team)
            .into_iter()
            .map(|o| {
                let d = dist(self.pos(o), p);
                if d < radius {
                    1.0 - d / radius
                } else {
                    0.0
                }
            })
            .sum()
    }

    /// True when the opposing goalkeeper is stranded out of position (open net).
    fn open_goal(&self, team: usize, from: (f32, f32)) -> bool {
        let goal = self.goal_centre(team);
        let Some(k) = self.keeper(1 - team) else { return true };
        let kp = self.pos(k);
        let (lane, t) = segment_distance(kp, from, goal);
        let in_lane = t > 0.02 && t < 1.02 && lane < 2.2;
        !in_lane && (dist(kp, goal) > 6.5 || (kp.1 - goal.1).abs() > GOAL_WIDTH * 0.52)
    }

    fn shot_xg(&self, i: usize) -> f32 {
        let team = self.agents[i].team;
        let p = self.pos(i);
        let (gx, gy) = self.goal_centre(team);
        let d = dist(p, (gx, gy)).max(1.0);
        let dx = (gx - p.0).abs().max(0.5);
        let half = GOAL_WIDTH / 2.0;
        let angle = ((p.1 - gy + half) / dx).atan() - ((p.1 - gy - half) / dx).atan();
        let angle = angle.abs();
        let open = self.open_goal(team, p);
        let cap = if open { 0.90 } else { 0.62 };
        let open_mult = if open { 1.65 } else { 1.0 };
        let base = (0.3 * open_mult * (-(d - 11.0) * 0.1).exp() * (angle / 0.64).powf(0.7)).min(cap);
        let pressure = self.pressure(i, 2.5);
        // Outfield defenders between the ball and the goal block the share
        // of it they cover. A man right in front of the shooter covers all
        // of it; one standing deep, where the angle has opened out, only
        // the metre or so he can get a body or a leg to.
        let mut through = 1.0f32;
        for o in self.on_pitch(1 - team) {
            if self.agents[o].slot.position == GK {
                continue;
            }
            let op = self.pos(o);
            let (lane, t) = segment_distance(op, p, (gx, gy));
            if t > 0.02 && t < 0.98 {
                let open = (half * t).max(0.3);
                let covered = ((lane + 0.55).min(open) - (lane - 0.55).max(-open)).max(0.0) / (2.0 * open);
                through *= 1.0 - covered.min(0.9);
            }
        }
        (base * (1.0 - 0.5 * pressure).max(0.25) * through).clamp(0.003, cap)
    }

    /// The chance a shot by a player of `team` from `p` goes in, as a player
    /// reads it when he decides: the real odds of a shot like it (the same
    /// model as the statistics' xG, which matches how often the engine's
    /// shots go in), with `pressure` the weight of opponents on him, and
    /// cut by the share of the goal that defenders between him and it cover.
    /// The same reading serves for the shooter and for a team-mate he could
    /// pass to, so a shot and a pass are judged in one currency.
    fn chance_at(&self, team: usize, p: (f32, f32), pressure: f32) -> f32 {
        let (gx, gy) = self.goal_centre(team);
        let d = dist(p, (gx, gy)).max(1.0);
        let dx = (gx - p.0).abs().max(0.3);
        let half = GOAL_WIDTH / 2.0;
        let angle = (((p.1 - gy + half) / dx).atan() - ((p.1 - gy - half) / dx).atan()).abs();
        let mut logit = -2.54 + 2.3 * angle - 0.064 * d - 0.35 * pressure.min(2.0);
        if self.open_goal(team, p) {
            logit += 1.6;
        }
        let mut through = 1.0f32;
        for o in self.on_pitch(1 - team) {
            if self.agents[o].slot.position == GK {
                continue;
            }
            let (lane, t) = segment_distance(self.pos(o), p, (gx, gy));
            if t > 0.02 && t < 0.98 {
                let open = (half * t).max(0.3);
                let covered = ((lane + 0.55).min(open) - (lane - 0.55).max(-open)).max(0.0) / (2.0 * open);
                through *= 1.0 - covered.min(0.9);
            }
        }
        (through / (1.0 + (-logit).exp())).clamp(0.003, 0.95)
    }

    /// The chance a header from here goes in, by distance, angle and how
    /// tightly the header is challenged. Like any xG it ignores who heads it.
    fn header_xg(&self, i: usize) -> f32 {
        let team = self.agents[i].team;
        let p = self.pos(i);
        let (gx, gy) = self.goal_centre(team);
        let d = dist(p, (gx, gy)).max(1.0);
        let dx = (gx - p.0).abs().max(0.5);
        let half = GOAL_WIDTH / 2.0;
        let angle = (((p.1 - gy + half) / dx).atan() - ((p.1 - gy - half) / dx).atan()).abs();
        let base = 0.34 * (-(d - 5.0).max(0.0) * 0.17).exp() * (angle / 0.9).min(1.4).powf(0.6);
        let pressure = self.pressure(i, 2.0).min(2.0);
        (base * (1.0 - 0.35 * pressure).max(0.35)).clamp(0.005, 0.55)
    }

    /// The expected-goals value the statistics show for a shot by `c` from
    /// where the ball is: the share of shots like it that go in in real
    /// football. It goes by the distance, the angle of goal he can see,
    /// head or foot, how tightly he is challenged and whether the keeper is
    /// there to beat, and like any xG it ignores who takes the shot. Open
    /// play, central: about 0.4 from 6 m, 0.15 from the penalty spot, 0.07
    /// from the edge of the box and 0.03 from 25 m. A header is worth about
    /// half a shot with the foot from the same spot.
    pub(super) fn xg_stat(&self, c: usize, header: bool, free_kick: bool) -> f32 {
        let team = self.agents[c].team;
        let p = self.ball_pos();
        let (gx, gy) = self.goal_centre(team);
        let d = dist(p, (gx, gy)).max(1.0);
        if free_kick {
            // A direct free kick: about 0.09 from 20 m, 0.06 from 25 m.
            return (0.1 * (-(d - 18.0).max(0.0) * 0.07).exp()).clamp(0.02, 0.1);
        }
        let dx = (gx - p.0).abs().max(0.3);
        let half = GOAL_WIDTH / 2.0;
        let angle = (((p.1 - gy + half) / dx).atan() - ((p.1 - gy - half) / dx).atan()).abs();
        let mut logit = -2.54 + 2.3 * angle - 0.064 * d;
        if header {
            logit -= 0.9;
        }
        logit -= 0.35 * self.pressure(c, 2.0).min(2.0);
        if self.open_goal(team, p) {
            logit += 1.6;
        }
        (1.0 / (1.0 + (-logit).exp())).clamp(0.005, 0.95)
    }

    fn decide(&mut self, c: usize) {
        let team = self.agents[c].team;
        // Weighing an arriving ball first time: only a pass can be played
        // off it, against controlling it (`first_time_look`).
        let fl = self.first_look;
        let p = self.pos(c);
        let instr = self.instr(team).clone();
        let mentality = f32::from(instr.mentality) / 100.0;
        let directness = f32::from(instr.directness) / 100.0;
        let decisions = self.attr(c, |a| a.decisions);
        let mut noise_sd = (0.025 * (1.25 - decisions)).max(0.004);
        // Late in the game a player who loses concentration makes more
        // wrong choices, more so when tired.
        let conc = self.attr(c, |a| a.concentration);
        let late = (self.clock / (90.0 * 60.0)).min(1.2);
        noise_sd *= 1.0 + crate::pds::tuning::live::LAPSE() * (0.65 - conc).max(0.0) * late * (1.4 - self.agents[c].fitness);
        if instr.creative_freedom != 50 {
            noise_sd *= 0.7 + 0.6 * f32::from(instr.creative_freedom) / 100.0;
        }
        if self.focus[team] > 0.0 {
            noise_sd *= 1.0 - FOCUS_NOISE_CUT() * self.focus[team];
        }
        // A side still learning its tactic, and players who like to do their
        // own thing, decide less predictably.
        let drill = self.sheets[team].drill;
        if drill.in_possession < 1.0 {
            noise_sd *= 1.0 + 0.6 * (1.0 - drill.in_possession);
        }
        let discipline = self.discipline(c);
        if discipline < 1.0 {
            noise_sd *= 1.25 - 0.4 * discipline;
        }
        let imprint_hesitation: f32 = self.agents[c].player.imprints.iter().map(|imp| imp.hesitation).sum::<f32>().clamp(0.0, 0.18);
        if imprint_hesitation > 0.0 {
            noise_sd *= 1.0 + imprint_hesitation * 2.5;
        }
        let adv = instr.advanced.clone();
        let is_gk = self.agents[c].slot.position == GK;
        let b = *self.beh(c);
        let opp = self.instr(1 - team).clone();
        let goal_kick = std::mem::take(&mut self.goal_kick);
        // A dead ball has to be played: no running with it, no shot from a
        // throw, and a throw only goes so far.
        let (dead, throw) = (self.dead_ball, self.throw);
        if is_gk && instr.distribution == Distribution::Long && self.pressure(c, 2.0) < 0.9 {
            self.clear(c);
            return;
        }
        // A goal kick, mixed: some go long, as often as the side's style and
        // the opponent's press make worth it.
        if is_gk && goal_kick && instr.distribution == Distribution::Mixed && self.rng.chance(f64::from(self.goal_kick_long(team))) {
            self.clear(c);
            return;
        }
        // Long to the target man, or a quick throw to start a counter.
        if is_gk && self.pressure(c, 2.0) < 0.9 {
            let to = match instr.distribution {
                Distribution::TargetMan => self.target_man(c),
                Distribution::QuickThrow if !goal_kick && !dead => self.quick_throw_target(c),
                _ => None,
            };
            if let Some(m) = to {
                self.pass(c, m);
                return;
            }
        }
        // A no-nonsense keeper kicks it long unless someone is free nearby.
        if is_gk && b.short < 0.8 && self.pressure(c, 6.0) > 0.0 {
            self.clear(c);
            return;
        }
        // Forced onto the weaker foot by the opposition's instructions.
        let foot = self.foot_factor(c);
        let frac = self.to_frac(team, p.0);
        // Build-up from the back under pressure.
        let pressed = frac < 0.35 && self.pressure(c, 8.0) > 0.3;
        let (build_short, build_long) = match (pressed, instr.build_up) {
            (true, BuildUp::PlayThrough) => (1.15, 0.85),
            (true, BuildUp::Bypass) => (0.85, 1.25),
            _ => (1.0, 1.0),
        };

        // Standing on the ball with a man closing in is how it gets lost.
        let closing = self.pressure(c, 3.5).min(1.0);
        // Keeping it means still having it when he looks again: he judges
        // that by where the men around him will be by then, not where they
        // stand now, so a man running at him counts before he arrives.
        let hold_ahead = HOLD_AHEAD();
        let closing_ahead = self
            .on_pitch(1 - team)
            .into_iter()
            .map(|o| {
                let a = &self.agents[o];
                let d = dist((a.x + a.vx * hold_ahead, a.y + a.vy * hold_ahead), p);
                (1.0 - d / 3.5).max(0.0)
            })
            .sum::<f32>()
            .max(closing)
            .min(1.0);
        // Time is not free either. Men who are not goal-side of him now but
        // will be by the time he looks again (chasing back, or running
        // across) take away much of what his spot is worth: through on goal,
        // stopping on the ball lets them back in.
        let goal_at = self.goal_centre(team);
        let d_goal_now = dist(p, goal_at).max(0.1);
        let gate_step = (0.4 * d_goal_now).min(4.0);
        let gate = (p.0 + (goal_at.0 - p.0) / d_goal_now * gate_step, p.1 + (goal_at.1 - p.1) / d_goal_now * gate_step);
        let recovering = if is_gk || dead {
            0
        } else {
            self.on_pitch(1 - team)
                .into_iter()
                .filter(|&o| {
                    self.agents[o].slot.position != GK
                        && dist(self.pos(o), goal_at) >= d_goal_now - 1.0
                        && self.reach_time(o, gate, 1.0) + (self.agents[o].react_at - self.clock).max(0.0) <= RECOVER_LOOK()
                })
                .count()
        };
        let kept_worth = (1.0 - HOLD_RECOVER()).powi(recovering as i32);
        // Keeping it a moment longer is worth what his spot will be worth
        // then: with open grass ahead he works the ball into it as he looks
        // up, hemmed in he is where he is.
        let fwd = if team == 0 { 1.0 } else { -1.0 };
        let mut room = 16.0f32;
        for o in self.on_pitch(1 - team) {
            let (lane, t) = segment_distance(self.pos(o), p, (p.0 + fwd * 16.0, p.1));
            if lane < 3.2 && t > 0.0 {
                room = room.min(t * 16.0);
            }
        }
        let drift = if is_gk || dead { 0.0 } else { (room - 4.0).clamp(0.0, HOLD_DRIFT()) };
        let hold_spot = ((p.0 + fwd * drift).clamp(1.0, self.length() - 1.0), p.1);
        // What the side has in the ball where it is now: losing it costs
        // that, whatever the option that loses it.
        let own_worth = self.worth(team, p);
        // Holding on is a choice like any other, judged with the same error
        // (it used to be the only one seen perfectly).
        // A misreading stays with him while he has the ball: each time he
        // looks again he sees much what he saw a moment ago, so a spell on
        // the ball is not a fresh lottery every second, where sooner or
        // later a poor option gets lucky. The error of any one look is as
        // large as it ever was.
        // The kept part fades as the spell goes on (`READ_FADE`): a few
        // seconds later the picture has changed and he reads it afresh, so
        // one early misreading cannot keep him on the ball for half a minute.
        let stick = f64::from(READ_STICK());
        let fresh_w = (1.0 - stick * stick).max(0.0).sqrt();
        let spell = self.cond.seed.rotate_left(29) ^ (u64::from(self.held_at.to_bits()) << 16) ^ (c as u64);
        let since = f64::from(((self.clock - self.held_at) / READ_FADE().max(0.05)).max(0.0));
        let (phase, w) = (since.floor() as u64, since.fract());
        let blend = ((1.0 - w) * (1.0 - w) + w * w).sqrt();
        // What he misreads is the odds of each option, not its worth after
        // the event: the error goes on the log-odds of the thing he is
        // judging (a pass arriving, a shot going in, getting past his man,
        // keeping the ball), so a sure ball stays near sure and a coin flip
        // can look much better or worse than it is. Being spoilt for choice
        // between a dozen sure sideways balls does not make one of them look
        // better than keeping the ball, as an error on each option's worth
        // did (the best of many draws beats one).
        let logit_sd = f64::from(READ_LOGIT() * noise_sd / (0.025 * (1.25 - 0.7)));
        let read_z = move |rng: &mut Rng, kind: u8, idx: usize| -> f64 {
            let key = spell ^ (((u64::from(kind) << 32) | idx as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15));
            let at = |k: u64| Rng::new(key ^ k.wrapping_mul(0xD1B5_4A32_D192_ED03)).normal(0.0, 1.0);
            let kept = ((1.0 - w) * at(phase) + w * at(phase + 1)) / blend;
            stick * kept + fresh_w * rng.normal(0.0, 1.0)
        };
        let misread = move |rng: &mut Rng, p: f32, kind: u8, idx: usize| -> f32 {
            let p = f64::from(p.clamp(0.005, 0.995));
            // An even spread of errors on the log-odds makes a small chance
            // look bigger on average, and a big one smaller. The last term
            // takes that lean out, so he is wrong either way as often.
            let l = (p / (1.0 - p)).ln() + logit_sd * read_z(rng, kind, idx) - logit_sd * logit_sd * (0.5 - p);
            (1.0 / (1.0 + (-l).exp())) as f32
        };
        // Keeping it: how sure he is of still having it when he looks
        // again, as he reads it, and what his spot will be worth then.
        let keep = {
            let mut rng = std::mem::replace(&mut self.rng, Rng::new(0));
            let q = if closing_ahead > 0.0 { misread(&mut rng, 1.0 - closing_ahead, 0, c) } else { 1.0 };
            self.rng = rng;
            q
        };
        // Controlling an arriving ball, his touch may not kill it, and a
        // touch that is not clean can get away from him.
        let keep = keep * (1.0 - fl.map_or(0.0, |f| (f.miss * f.loose).min(1.0)));
        let lost = 1.0 - keep;
        let mut hold = self.worth(team, hold_spot) * kept_worth * (1.0 - 0.7 * lost) - 0.5 * lost * (self.worth(1 - team, p) + POSS_WORTH() * own_worth);
        if b.hold_up && frac > 0.55 {
            // Shield it and wait for runners.
            hold *= 1.4;
        }
        // Ahead late on, a player told to waste time takes it to the corner
        // flag and shields it there.
        let killing = (b.time_waste || (instr.time_wasting && self.waste(team) >= 2.0))
            && self.goals[team] > self.goals[1 - team]
            && self.clock > 80.0 * 60.0
            && frac > 0.72
            && !is_gk;
        if killing {
            hold = hold.max(0.0) + 0.05;
        }
        let mut best: (f32, u8, usize) = (hold, 0, c); // 0 hold
        let consider = |u: f32, kind: u8, idx: usize, best: &mut (f32, u8, usize)| {
            if u > best.0 {
                *best = (u, kind, idx);
            }
        };

        // Shoot.
        let goal = self.goal_centre(team);
        let d_goal = dist(p, goal);
        if d_goal < 33.0 && !is_gk && !dead && fl.is_none() && self.clock >= self.no_shot_until {
            let xg = {
                let real = self.chance_at(team, p, self.pressure(c, 2.0));
                let mut rng = std::mem::replace(&mut self.rng, Rng::new(0));
                let seen = misread(&mut rng, real, 1, c);
                self.rng = rng;
                seen
            };
            let skill = if d_goal > 18.0 { self.attr(c, |a| a.long_shots) } else { self.attr(c, |a| a.finishing) };
            let min_xg = match instr.shots {
                Amount::More => MIN_SHOT_XG() * 0.7,
                Amount::Less => MIN_SHOT_XG() * 1.4,
                Amount::Standard => MIN_SHOT_XG(),
            };
            // A shot is worth his chance of scoring as he reads it, in the
            // same currency as a pass: the chance the move ends in a goal.
            // His foot, his finishing and his mentality colour the reading,
            // around a typical finisher in a side of middling mentality.
            // Nothing scales shots up or down as a whole.
            let mut u = if xg < min_xg { -1.0 } else { xg * foot * (1.0 + 0.6 * (skill - 0.7)) * (1.0 + 0.3 * (mentality - 0.5)) };
            if u > 0.0 {
                u *= b.shoot;
                match instr.shots {
                    Amount::More => u *= 1.35,
                    Amount::Less => u *= 0.75,
                    Amount::Standard => {}
                }
                if d_goal > 18.0 {
                    if self.has(c, crate::model::PlayerTrait::ShootsFromDistance) {
                        u *= 1.5;
                    }
                    if instr.patience == Patience::WorkIntoBox {
                        u *= 0.6;
                    }
                    if instr.shots == Amount::Less {
                        u *= 0.6;
                    }
                }
                let imprint_shot_bias: f32 = self.agents[c].player.imprints.iter().map(|imp| imp.shot_bias).sum::<f32>().clamp(-0.35, 0.25);
                if imprint_shot_bias != 0.0 && (d_goal > 15.0 || xg < 0.14) {
                    u *= 1.0 + imprint_shot_bias;
                }
                u *= self.pds_behavior(c).shot_greed;
            }
            consider(u, 1, c, &mut best);
        }

        // Cross from wide attacking areas.
        let wide = p.1 < 14.0 || p.1 > self.width() - 14.0;
        let cross_from = match instr.patience {
            Patience::EarlyCrosses => 0.65,
            Patience::WorkIntoBox => 0.83,
            Patience::Standard => 0.75,
        } + b.cross_from;
        if frac > cross_from && wide && !is_gk && !throw && fl.is_none() {
            let in_box = self.on_pitch(team).into_iter().filter(|&i| i != c && dist(self.pos(i), goal) < 18.0).count() as f32;
            // How well he will put it in, as he reads it.
            let delivery = {
                let real = (0.6 + 0.8 * self.attr(c, |a| a.crossing)) / 1.4;
                let mut rng = std::mem::replace(&mut self.rng, Rng::new(0));
                let seen = misread(&mut rng, real, 2, c);
                self.rng = rng;
                seen * 1.4
            };
            let mut u = (0.03 + 0.025 * in_box) * delivery;
            u *= b.cross * foot;
            if (b.cutback || adv.cutbacks) && frac > 0.86 {
                // Look for the pull-back first.
                u *= 0.6;
            }
            if adv.play_for_set_pieces {
                // Crosses into a crowd win corners.
                u *= 1.1;
            }
            match opp.cross_engagement {
                CrossEngagement::Stop => u *= 0.75,
                CrossEngagement::Invite => u *= 1.2,
                CrossEngagement::Balanced => {}
            }
            consider(u, 2, c, &mut best);
        }

        // Passes.
        let vision = self.attr(c, |a| a.vision);
        // A pass is valued at its worth, risk included. Beyond that a side
        // set up to defend, or protecting a lead late on, prefers the sure
        // ball; one chasing the game gambles; and a player under pressure
        // without the composure for it takes the safe option.
        let caution = {
            let second_half = ((self.clock / 60.0 - 45.0) / 45.0).clamp(0.0, 1.0);
            let lead = f32::from(self.effective_diff(team).clamp(-2, 2));
            let nerves = closing * (0.75 - self.attr(c, |a| a.composure)).max(0.0);
            (SAFE_MENTALITY() * (0.5 - mentality) + SAFE_SCORE() * lead * second_half + SAFE_NERVES() * nerves).clamp(-0.3, 0.8)
        };
        let short_gk = is_gk && instr.distribution == Distribution::Short;
        let max_range = if throw { 13.0 + 15.0 * self.attr(c, |a| a.long_throws) } else { 22.0 + 45.0 * vision + if is_gk && !short_gk { 25.0 } else { 0.0 } };
        let switcher = self.has(c, crate::model::PlayerTrait::LikesToSwitchPlay);
        // In the zone he tries the ambitious pass; rattled, the safe one.
        let free = self.freedom(c);
        let mut best_pass: Option<(f32, usize)> = None;
        let carrier_yf = self.y_frac(team, p.1);
        let mates = self.on_pitch(team);
        let mut pass_options: Vec<(f32, usize)> = Vec::new();
        // The line for a ball played now, or none where nobody can be offside.
        let line = if throw || self.no_offside { None } else { Some(self.offside_line(team).max(frac)) };
        // Weighing a ball first time, each pass is looked at twice: played
        // off the arriving ball now (round 0), and played once he has it
        // under control, with the men closing in meanwhile (round 1). The
        // second is part of what controlling it is worth.
        let later = fl.map(|f| self.pass_odds_after(c, f.wait));
        let rounds: Vec<(u8, usize)> = (0..if fl.is_some() { 2 } else { 1 }).flat_map(|r| mates.iter().map(move |&m| (r, m))).collect();
        let mut wait_best = f32::NEG_INFINITY;
        for &(round, m) in &rounds {
            if m == c {
                continue;
            }
            let target = self.lead_point(m);
            let d = dist(p, target);
            if d > max_range || d < 4.0 {
                continue;
            }
            let to_gk = self.agents[m].slot.position == GK;
            // Waiting for a first touch costs the receiver time too.
            let delay = if round == 1 { fl.map_or(0., |f| f.wait) } else { 0. };
            let arrival = delay + self.pass_time(team, p, target, to_gk);
            // A ball to a man who is offside is a free kick to them.
            let onside = line.map_or(1.0, |at| self.onside_read(m, at));
            // The chance it arrives, as he reads it. A ball in the air also
            // has a chance of being won back if it does not.
            let mut second = None;
            let mut now = || {
                let read = self.pass_read(c, p, m, target);
                second = read.second;
                read.odds
            };
            let ps = {
                let real = match (fl, &later) {
                    // Controlled first, the pass waits on the touch too.
                    (Some(f), Some(odds)) if round == 1 => odds[m] * (1.0 - (f.miss * f.loose).min(1.0)),
                    // Off the arriving ball it goes astray as often as his
                    // touch would fail to kill it.
                    (Some(f), _) => now() * (1.0 - f.miss),
                    _ => now(),
                } * onside;
                let mut rng = std::mem::replace(&mut self.rng, Rng::new(0));
                // The last scan changes his estimate of the odds, never
                // the worth of the position after the ball arrives.
                let odds = self.read_pass(c, m, target, vision, decisions, arrival);
                let predicted = real * odds / (1. - real + real * odds);
                let seen = misread(&mut rng, predicted, 3 + 3 * round, m);
                self.rng = rng;
                seen
            };
            // What the receiver can do with it: shoot, if he will have a
            // chance there once he has controlled it with men closing in,
            // or carry the move on from that spot.
            let rec_press_now = self.pressure_at(team, target, 2.5);
            let control = (0.75 + 0.25 * self.attr(m, |a| a.first_touch)) * (1.0 - 0.4 * rec_press_now.min(1.5)).max(0.3);
            let his_shot = if to_gk { 0.0 } else { self.chance_at(team, target, rec_press_now) * control };
            // With room an outfield receiver carries it on into open grass
            // before he is met: the pass is worth where he will have it then.
            let (drift, free_time) = if to_gk { (0.0, 0.0) } else { self.receive_drift(team, target, arrival) };
            let fwd = if team == 0 { 1.0 } else { -1.0 };
            let carried = ((target.0 + fwd * drift).clamp(1.0, self.length() - 1.0), target.1);
            let met = 1.0 - WORTH_PRESSED() * self.pressure_at(team, carried, 3.0).min(1.0);
            let gain = (self.worth(team, carried) * met).max(his_shot);
            // Can a team-mate see a better continuation than carrying or
            // shooting? The first ball can still go sideways or backwards.
            let gain = if !dead && !throw && !is_gk {
                self.link_value(c, m, target, free_time, gain)
            } else {
                gain
            };
            let long = d > 30.0;
            let progress = self.to_frac(team, target.0) - frac;
            let back = (p.0 - target.0) * fwd > 0.5 * d;
            // Directness and risk-taking apply to progressive or switching long
            // balls, not 30+ m backward retreats. Short-passing preferences scale
            // down direct balls; they must not inflate passes above 1.0 over
            // holding, carrying or shooting in the same goal-probability currency.
            let style = if (long && !back) || progress > 0.15 {
                (0.85 + 0.35 * directness) * b.risk * build_long * free
            } else {
                ((1.08 - 0.25 * directness) * b.short * build_short).min(1.0)
            };
            let loss = self.worth(1 - team, target) * 1.1 + self.pass_stake(frac) * own_worth;
            let rec_press = self.pressure_at(team, target, 3.6).min(1.5);
            // Deep in his own half the next pass counts too: a team-mate
            // who gets it with a man on him may lose it before he can play
            // it on, and then the ball is loose near his own goal.
            let own_third = frac < 0.33 && self.to_frac(team, target.0) < 0.33;
            let kept = if own_third { ps * (1.0 - NEXT_PASS_LOSS() * rec_press) } else { ps };
            // Direction and third-man runs already change the reception
            // spot, lane, next action and loss cost. A square ball across
            // goal faces the same defender race as any other delivery.
            // A ball in the air he does not take cleanly is loose, and either
            // side picks it up: theirs where it dropped, his own no nearer
            // to goal than defenders head it clear.
            if round == 1 && !throw && self.pass_lofted(team, p, target, to_gk) {
                second = Some(self.air_ball(m, p, target, 0.0).second);
            }
            let stray = if let Some(second) = second.map(|s| s * onside) {
                let goal = self.goal_centre(team);
                let out = dist(target, goal).max(SECOND_DROP());
                second * self.worth(team, (goal.0 - fwd * out, goal.1)) - (1.0 - second) * loss
            } else {
                -loss
            };
            let mut u = (kept * gain + (1.0 - kept) * stray) * style;
            if u > 0.0 {
                // How much he favours the sure ball beyond its worth comes
                // from the side's mentality, the score and his nerve.
                u *= ps.powf(caution);
                u *= self.beh(m).target;
                match self.partners(c, m) {
                    Some(crate::tactics::PartnerKind::OneTwo) => u *= 1.25,
                    Some(_) => u *= 1.1,
                    None => {}
                }
                let yf = self.y_frac(team, target.1);
                let lean = match instr.focus {
                    Focus::Mixed => false,
                    Focus::Left => yf < 0.35,
                    Focus::Right => yf > 0.65,
                    Focus::Centre => (0.3..=0.7).contains(&yf),
                    Focus::Flanks => !(0.3..=0.7).contains(&yf),
                };
                if lean {
                    u *= 1.1;
                }
                let inward = (yf - 0.5).abs() < (carrier_yf - 0.5).abs();
                if (opp.trap == Trap::Outside && inward) || (opp.trap == Trap::Inside && !inward) {
                    u *= 0.92;
                }
                if short_gk && !long {
                    u *= 1.2;
                }
                if is_gk {
                    u *= self.keeper_target(team, m, progress);
                    if opp.prevent_short_gk && !long {
                        u *= 0.75;
                    }
                    if goal_kick && instr.distribution == Distribution::Short && long {
                        u *= 0.5;
                    }
                }
                if long && !back && self.beh(m).hold_up {
                    u *= 1.1;
                }
                // Switches of play across the pitch.
                let across = (yf - carrier_yf).abs();
                if across > 0.45 && d > 25.0 {
                    match adv.switch_play {
                        Amount::More => u *= 1.25,
                        Amount::Less => u *= 0.8,
                        Amount::Standard => {}
                    }
                    if self.beh(m).weak_side {
                        u *= 1.15;
                    }
                    if switcher {
                        u *= 1.25;
                    }
                }
                // The spaces between full-back and centre-back.
                let tf = self.to_frac(team, target.0);
                let half_space = tf > 0.55 && ((0.18..0.36).contains(&yf) || (0.64..0.82).contains(&yf));
                if half_space && (adv.half_spaces || self.beh(m).half_space) {
                    u *= 1.12;
                }
                let overloaded = match adv.overload {
                    Overload::None => false,
                    Overload::Left => yf < 0.4,
                    Overload::Right => yf > 0.6,
                    Overload::Centre => (0.33..=0.67).contains(&yf),
                };
                if overloaded {
                    u *= 1.08;
                }
                // Balls in behind for runners.
                if progress > 0.1 && tf > self.offside_line(team) - 0.05 {
                    u *= b.through;
                }
                // Pull-backs from the byline to the edge of the box.
                let d_target_goal = dist(target, goal);
                if frac > 0.84 && !(0.25..=0.75).contains(&carrier_yf) && (0.3..=0.7).contains(&yf) && (8.0..20.0).contains(&d_target_goal) {
                    let mut bonus = if b.cutback {
                        1.5
                    } else if adv.cutbacks {
                        1.4
                    } else {
                        1.0
                    };
                    if bonus > 1.0 && opp.advanced.track_runners {
                        bonus = 1.0 + (bonus - 1.0) * 0.6;
                    }
                    u *= bonus;
                }
                // The keeper as an extra passer under pressure.
                if adv.keeper_in_build_up && self.agents[m].slot.position == GK && frac < 0.4 && self.pressure(c, 6.0) > 0.2 {
                    u *= 1.6;
                }
                if adv.keeper_in_build_up && is_gk && !long {
                    u *= 1.15;
                }
            }
            let mate_id = self.agents[m].player.id;
            let mut imprint_pass = 0.0f32;
            for imp in &self.agents[c].player.imprints {
                if imp.target == Some(mate_id) {
                    imprint_pass += imp.pass_bias;
                } else if imp.target.is_none() && imp.pass_bias > 0.0 {
                    imprint_pass += imp.pass_bias * 0.5;
                }
            }
            if imprint_pass != 0.0 {
                u *= 1.0 + imprint_pass.clamp(-0.25, 0.35);
            }
            if u > 0.0 {
                u *= self.pds_behavior(c).pass_mult;
            }
            if round == 1 {
                wait_best = wait_best.max(u);
                continue;
            }
            pass_options.push((u, m));
        }
        if fl.is_some() {
            // Controlling it keeps the ball and the pass he could play next.
            consider(wait_best, 0, c, &mut best);
        }
        // Every option is seen through the same haze (each read with its
        // own error on its odds), and the player goes with whatever looks
        // best to him.
        for (u, m) in pass_options {
            if best_pass.is_none_or(|b| u > b.0) {
                best_pass = Some((u, m));
            }
            consider(u, 3, m, &mut best);
        }

        // Clear it. In his own third, putting it upfield is judged like any
        // other choice and in the same currency: it is usually lost, but far
        // from his goal, where a pass that goes wrong leaves the ball loose
        // in front of it. He looks at it in his own box, or deep with a man
        // closing him down. In his own box the team's instruction leans him
        // one way or the other, and so does his temperament (a no-nonsense
        // defender has little composure on the ball and clears more).
        let in_own_box = self.in_box(team, p);
        if !is_gk && !dead && !throw && fl.is_none() && (in_own_box || (frac < 0.25 && closing > 0.4)) {
            let dir = if team == 0 { 1.0 } else { -1.0 };
            let w = self.width();
            let land = ((p.0 + dir * 40.0).clamp(1.0, self.length() - 1.0), if p.1 < w / 2.0 { w * 0.25 } else { w * 0.75 });
            let keep = {
                let mut rng = std::mem::replace(&mut self.rng, Rng::new(0));
                let seen = misread(&mut rng, CLEAR_KEEP(), 5, c);
                self.rng = rng;
                seen
            };
            let mut u = keep * self.worth(team, land) - (1.0 - keep) * self.worth(1 - team, land);
            if in_own_box {
                // Clear more decisively on a loose touch. A team playing out
                // can still make an emergency clearance under pressure.
                let risk = (0.55 * closing + 0.45 * self.exposure(c)).clamp(0., 1.);
                u += match adv.own_box {
                    OwnBox::Clear => WORTH_FLOOR() * (1.5 + 1.5 * risk),
                    OwnBox::PlayOut => -WORTH_FLOOR() * (2.0 - risk),
                    OwnBox::Balanced => 0.0,
                };
            }
            u += 1.3 * WORTH_FLOOR() * (1.0 - b.composure);
            consider(u, 5, c, &mut best);
        }

        // Dribble forward.
        if !is_gk && !dead && fl.is_none() {
            // Carry towards goal; cutting inside or down the line on request.
            let lean = (0.15 + 0.3 * b.cut_inside).clamp(-0.4, 0.6);
            let dir_x = if team == 0 { 1.0 } else { -1.0 };
            let ahead_y = (p.1 + (goal.1 - p.1) * lean).clamp(1.0, self.width() - 1.0);
            let probe = (p.0 + dir_x * 16.0, ahead_y);
            // Distance to the nearest unbeaten opponent in the forward corridor (up to 16m).
            let mut clear_ahead = 16.0_f32;
            for o in self.on_pitch(1 - team) {
                if self.agents[o].beaten_timer > 0.0 {
                    continue;
                }
                let op = self.pos(o);
                let (lane, t) = segment_distance(op, p, probe);
                if lane < 3.2 && t > 0.0 {
                    clear_ahead = clear_ahead.min(t * 16.0);
                }
            }
            let carry_step: f32 = if clear_ahead > 11.0 { 10.5 } else { 7.0 };
            // Clean through, with no outfielder goal-side of him, he runs at
            // the goal (at the near half of it, to keep the angle open), not
            // on down his channel to the corner of the box.
            let through = d_goal < THROUGH_RUN()
                && !self.on_pitch(1 - team).into_iter().any(|o| self.agents[o].slot.position != GK && dist(self.pos(o), goal) < d_goal - 1.0);
            let ahead = if through {
                let aim = (goal.0, goal.1 + (p.1 - goal.1).clamp(-GOAL_WIDTH * 0.3, GOAL_WIDTH * 0.3));
                let da = dist(p, aim).max(0.1);
                let step = carry_step.min(da - 1.0).max(1.0);
                ((p.0 + (aim.0 - p.0) / da * step).clamp(1.5, self.length() - 1.5), (p.1 + (aim.1 - p.1) / da * step).clamp(1.0, self.width() - 1.0))
            } else {
                ((p.0 + dir_x * carry_step).clamp(1.5, self.length() - 1.5), ahead_y)
            };
            // Every defender who can get to his path before he does has to
            // be beaten there: a race of the carrier's speed with the ball
            // against each man's pace and how soon he reads it. One who gets
            // there with time to set himself is harder to go past than one
            // who only just arrives.
            let one = clamp01(0.15 + 0.35 * self.attr(c, |a| a.dribbling) + 0.1 * self.move_attr(c, |a| a.agility)) * (0.7 + 0.3 * foot);
            let run_len = dist(p, ahead).max(0.1);
            let with_ball = self.max_speed(c) * (0.75 + 0.15 * self.attr(c, |a| a.dribbling));
            let dribbling = self.attr(c, |a| a.dribbling);
            let mut in_front = 0i32;
            let mut beat = 1.0f32;
            for o in self.on_pitch(1 - team) {
                if self.agents[o].beaten_timer > 0.0 || (self.agents[o].slot.position == GK && !self.in_box(1 - team, ahead)) {
                    continue;
                }
                let op = self.pos(o);
                let react = (0.5 - 0.35 * self.anticipation(o)).max(0.1);
                let speed_o = self.max_speed(o) * 0.92;
                // The earliest point of the run he can be at first, and by how much.
                let mut lead: Option<f32> = None;
                for s in [0.2f32, 0.4, 0.6, 0.8, 1.0] {
                    let pt = (p.0 + (ahead.0 - p.0) * s, p.1 + (ahead.1 - p.1) * s);
                    let t_c = s * run_len / with_ball;
                    let t_o = react + (dist(op, pt) - 1.2).max(0.0) / speed_o;
                    if t_o <= t_c {
                        lead = Some(t_c - t_o);
                        break;
                    }
                }
                if let Some(spare) = lead {
                    let duel = (one + 0.2 * (dribbling - self.attr(o, |a| a.tackling))).clamp(0.1, 0.95);
                    let set = (spare / 0.6).clamp(0.0, 1.0);
                    // A man coming from behind him or from the side is in a
                    // race: he may catch him and go through the back of him,
                    // but he is not set in front to be taken on.
                    let od = dist(op, p).max(0.1);
                    let front = ((op.0 - p.0) * (ahead.0 - p.0) + (op.1 - p.1) * (ahead.1 - p.1)) / (od * run_len);
                    if front > 0.3 {
                        in_front += 1;
                        beat *= 0.95 + (duel - 0.95) * set;
                    } else {
                        let duel = (duel + CHASE_DUEL()).min(0.95);
                        beat *= 0.95 + (duel - 0.95) * set;
                    }
                }
            }
            // Preserve chasing-defender odds when nobody is set in front, and
            // cap an uncontested carry into empty grass at the same 0.99 floor
            // as an uncontested short pass.
            beat = beat.min(0.99);
            // Running with the ball while a man snaps at the heels is a risk too.
            let beat = {
                let real = beat * (1.0 - 0.6 * closing);
                let mut rng = std::mem::replace(&mut self.rng, Rng::new(0));
                let seen = misread(&mut rng, real, 4, c);
                self.rng = rng;
                seen
            };
            let mut u = beat * self.worth(team, ahead) * (0.9 + 0.2 * mentality) - (1.0 - beat) * (self.worth(1 - team, p) + POSS_WORTH() * own_worth);
            if u > 0.0 {
                u *= b.dribble;
                if in_front > 0 {
                    u *= (1.0 + TAKE_ON_FLAIR() * (self.attr(c, |a| a.flair) - 0.5)).max(0.0);
                }
                match instr.dribbling {
                    Amount::More => u *= 1.25,
                    Amount::Less => u *= 0.7,
                    Amount::Standard => {}
                }
                if b.hold_up && frac > 0.55 {
                    u *= 0.8;
                }
                if adv.play_for_set_pieces && frac > 0.7 && !(0.25..=0.75).contains(&carrier_yf) {
                    // Take the full-back on to win a corner or a free kick.
                    u *= 1.2;
                }
                u *= self.pds_behavior(c).dribble_greed;
            }
            consider(u, 4, c, &mut best);
            if best.1 == 4 {
                self.dribble_target = Some(ahead);
            }
        }

        if fl.is_some() {
            // First time, or he controls it and the play goes on as usual.
            if best.1 == 3 {
                if !is_gk && frac >= 0.60 {
                    self.record_decision(c, best.1, best.2, foot);
                }
                self.settle_kick(Some(c));
                self.last_touch = c;
                self.record_touch(c);
                self.set_possession(team);
                self.first_time_pass = true;
                count(34);
                self.pass(c, best.2);
                self.first_look_played = true;
            }
            return;
        }
        let tempo = f32::from(instr.tempo) / 100.0;
        let gk_clears = if short_gk { self.pressure(c, 6.0) > 0.8 } else { self.pressure(c, 12.0) > 0.3 };
        if is_gk && gk_clears && best.1 == 3 && dist(p, self.pos(best.2)) < 30.0 {
            self.clear(c);
            return;
        }
        // Outfield defender emergency clearance: if trapped deep in your own box
        // under heavy pressure with no clean safe outlet, clear your lines!
        if !is_gk && !dead && frac < 0.20 && closing > 0.68 {
            let safe_outlet = best.1 == 3 && {
                let t = self.lead_point(best.2);
                self.pass_success(c, best.2, t).0 > 0.78 && self.pressure(best.2, 3.2) < 0.45
            };
            if !safe_outlet && best.0 < 0.11 {
                self.clear(c);
                return;
            }
        }
        if TRACE.load(std::sync::atomic::Ordering::Relaxed) {
            let pr = self.pressure(c, 3.0);
            eprintln!(
                "   DECIDE {} pressure={} best_pass={:.3} chosen_u={:.3} hold={:.3}",
                best.1,
                if pr > 0.4 { "hi" } else { "lo" },
                best_pass.map(|b| b.0).unwrap_or(-9.0),
                best.0,
                hold
            );
        }
        if !is_gk && !dead && (best.1 == 1 || (frac >= 0.60 && matches!(best.1, 2 | 3 | 4))) {
            self.record_decision(c, best.1, best.2, foot);
        }
        match best.1 {
            1 => {
                if TRACE.load(std::sync::atomic::Ordering::Relaxed) {
                    eprintln!(
                        "   SHOT by {} {:?} d={:.1} xg={:.2} pressure={:.2}",
                        c,
                        self.agents[c].slot.position,
                        d_goal,
                        self.shot_xg(c),
                        self.pressure(c, 3.0)
                    );
                    let mut near: Vec<(f32, usize)> = self.on_pitch(1 - team).into_iter().map(|o| (dist(self.pos(o), p), o)).collect();
                    near.sort_by(|a, b| a.0.total_cmp(&b.0));
                    let near: Vec<String> = near
                        .iter()
                        .take(5)
                        .map(|&(d, o)| {
                            format!("{:?}@{:.0},{:.0} d{:.1} bz{:.1}", self.agents[o].slot.position, self.agents[o].x, self.agents[o].y, d, self.agents[o].busy)
                        })
                        .collect();
                    eprintln!(
                        "      t={:.1} at ({:.0},{:.0}) got it from {:?} by {} from ({:.0},{:.0}) {:.1}s ago; near: {}",
                        self.clock,
                        p.0,
                        p.1,
                        self.kick.kind,
                        self.kick.kicker,
                        self.kick.from.0,
                        self.kick.from.1,
                        self.clock - self.kick.at,
                        near.join(" | ")
                    );
                }
                count(0);
                self.shoot(c, false)
            }
            2 => {
                count(6);
                self.cross(c)
            }
            3 => {
                let t = self.lead_point(best.2);
                let ps = self.pass_success(c, best.2, t).0;
                COUNTS[33].fetch_add((ps * 100.0) as u32, std::sync::atomic::Ordering::Relaxed);
                count(34);
                self.pass(c, best.2)
            }
            4 => {
                self.decision_timer = 0.8 + 0.8 * (1.0 - tempo);
                self.dribble_target = self.dribble_target.map(|to| self.run_on(c, to, self.decision_timer));
            }
            5 => self.clear(c),
            _ if dead => {
                // A dead ball goes to the best option there is.
                match best_pass {
                    Some((_, m)) => self.pass(c, m),
                    None => self.clear(c),
                }
            }
            _ => {
                // Hold the ball and look again; under pressure, clear it.
                let short_target =
                    is_gk && matches!(instr.gk_target, GkTarget::CentreBacks | GkTarget::FullBacks | GkTarget::Playmaker) && self.pressure(c, 2.5) < 0.6;
                let free_mate = if short_target {
                    mates
                        .iter()
                        .copied()
                        .find(|&m| m != c && self.keeper_target(team, m, 0.1) > 1.0 && self.pressure(m, 5.0) < 0.3 && dist(p, self.pos(m)) < 40.0)
                } else {
                    None
                };
                let crowded = self.pressure(c, 2.5) > 0.6 * b.composure.max(0.3) * if b.hold_up && frac > 0.55 { 1.5 } else { 1.0 };
                if let Some(m) = free_mate {
                    // Roll it out to the player the keeper is told to find.
                    self.pass(c, m);
                } else if (is_gk || frac < 0.5) && (crowded || (is_gk && self.pressure(c, 10.0) > 0.0 && b.composure <= 1.0)) {
                    self.clear(c);
                } else if !is_gk && !killing && (crowded || self.pressure(c, HOLD_ROOM()) > 0.0) {
                    // With a man near him he keeps it: body between the man
                    // and the ball, a step away from him, and he looks again
                    // for the lay-off or the turn. He does not walk on into
                    // the man. In the other half there is nothing to clear
                    // and usually nobody to clear it to, so he does not kick
                    // it away just because he is crowded: a ball forward is a
                    // pass or a cross he chooses because it scores.
                    //
                    // He shields by rolling the ball across, away from the
                    // man's side, not by backing off: a man goal-side of him
                    // would otherwise walk him all the way to his own corner.
                    // He rolls it towards the team-mate he would give it to,
                    // or away from the nearer touchline, and gives up at
                    // most `SHIELD_BACK` metres towards his own goal a step.
                    let (l, w) = (self.length(), self.width());
                    let dir = if team == 0 { 1.0 } else { -1.0 };
                    let (ax, ay) = match self.nearest(1 - team, p, None) {
                        Some(o) => {
                            let op = self.pos(o);
                            let d = dist(op, p).max(0.1);
                            ((p.0 - op.0) / d, (p.1 - op.1) / d)
                        }
                        None => (dir, 0.0),
                    };
                    let (nx, ny) = (-ay, ax);
                    let towards = match best_pass {
                        Some((_, m)) => {
                            let mp = self.pos(m);
                            (mp.0 - p.0) * nx + (mp.1 - p.1) * ny
                        }
                        None => (w / 2.0 - p.1) * ny,
                    };
                    let side = if towards.abs() > 0.5 {
                        towards.signum()
                    } else if (w / 2.0 - p.1) * ny >= 0.0 {
                        1.0
                    } else {
                        -1.0
                    };
                    let step = SHIELD_STEP();
                    let (mut sx, sy) = (side * nx * step + ax * 0.35 * step, side * ny * step + ay * 0.35 * step);
                    if sx * dir < -SHIELD_BACK() {
                        sx = -SHIELD_BACK() * dir;
                    }
                    self.dribble_target = Some(((p.0 + sx).clamp(1.5, l - 1.5), (p.1 + sy).clamp(1.5, w - 1.5)));
                    self.decision_timer = SHIELD_LOOK();
                } else if killing {
                    // Towards the corner flag, body between man and ball.
                    let flag = (self.attack_goal_x(team).clamp(1.0, self.length() - 1.0), if p.1 < self.width() / 2.0 { 1.0 } else { self.width() - 1.0 });
                    self.dribble_target = Some(flag);
                    self.decision_timer = 1.0 + 0.8 * (1.0 - tempo);
                } else {
                    // He works it on while he looks, as far as he reckoned
                    // when he weighed keeping it (`drift`), or a step where
                    // there is no room. On the byline there is no more pitch
                    // ahead: the step goes along the line towards the goal
                    // instead of into it.
                    let (l, w) = (self.length(), self.width());
                    let dir = if team == 0 { 1.0 } else { -1.0 };
                    let x = (p.0 + dir * drift.max(1.5)).clamp(1.5, l - 1.5);
                    let along = if (x - p.0).abs() < 0.75 && (p.1 - w / 2.0).abs() > GOAL_WIDTH / 2.0 + 1.0 { (w / 2.0 - p.1).signum() * 1.5 } else { 0.0 };
                    self.dribble_target = Some((x, (p.1 + along).clamp(1.5, w - 1.5)));
                    self.decision_timer = 0.6 + 0.8 * (1.0 - tempo);
                }
            }
        }
    }

    /// The chance `m` is onside for a ball played now, as the passer sees it.
    /// `line` is what `offside_line` gives, or the ball if it is further on.
    fn onside_read(&self, m: usize, line: f32) -> f32 {
        let over = (self.to_frac(self.agents[m].team, self.agents[m].x) - line) * self.length();
        1.0 / (1.0 + (over / OFFSIDE_READ().max(0.01) * 3f32.ln()).exp())
    }

    /// The offside line for an attacking team, as a fraction of the pitch in
    /// its own direction of play: the second-last opponent, at least halfway.
    fn offside_line(&self, team: usize) -> f32 {
        let mut fr: Vec<f32> = self.on_pitch(1 - team).into_iter().map(|o| self.to_frac(team, self.agents[o].x)).collect();
        fr.sort_by(|a, b| b.total_cmp(a));
        fr.get(1).copied().unwrap_or(1.0).max(0.5)
    }

    /// The opposition's instruction about one of our players, if any.
    fn opp_order(&self, i: usize) -> Option<&OppInstruction> {
        let team = self.agents[i].team;
        let list = &self.sheets[1 - team].opposition;
        if list.is_empty() {
            return None;
        }
        opp_instruction(list, self.agents[i].player.id, self.agents[i].slot.position)
    }

    /// The share of his kicks a player has to make with his weaker foot
    /// just now: a few always (the ball is where it is), more with a man on
    /// him and no time to shift it onto his good foot, most when the
    /// opposition shows him onto it and someone is close enough to do it.
    /// A dead ball he sets for his good foot.
    pub(super) fn weak_share(&self, c: usize) -> f32 {
        self.weak_share_at(c, self.pos(c))
    }

    fn weak_share_at(&self, c: usize, at: (f32, f32)) -> f32 {
        if self.dead_ball {
            return 0.0;
        }
        let mut w = WEAK_BASE() + WEAK_PRESSED() * self.pressure_at(self.agents[c].team, at, 3.0).min(1.0);
        if let Some(o) = self.opp_order(c) {
            if o.show != ShowFoot::Default && self.pressure_at(self.agents[c].team, at, 5.0) >= 0.2 {
                let pl = &self.agents[c].player;
                let left_weak = pl.foot(true) < pl.foot(false);
                let onto_weak = match o.show {
                    ShowFoot::Left => left_weak,
                    ShowFoot::Right => !left_weak,
                    _ => true,
                };
                w = if onto_weak { w.max(0.7) } else { w * 0.3 };
            }
        }
        w.clamp(0.0, 0.9)
    }

    /// How much a foot of quality `q` (0 to 1) spreads a kick, against a
    /// typical player's usual mix of feet (a weak foot near 38 for about
    /// one kick in five, so 1 + WEAK_FOOT x 0.085 on average).
    pub(super) fn foot_error(q: f32) -> f32 {
        (1.0 + WEAK_FOOT() * (0.85 - q).max(0.0)) / (1.0 + 0.085 * WEAK_FOOT())
    }

    /// The spread a player expects on his next kick from his feet: what he
    /// weighs when he decides.
    pub(super) fn foot_cost(&self, c: usize) -> f32 {
        self.foot_cost_at(c, self.pos(c))
    }

    fn foot_cost_at(&self, c: usize, at: (f32, f32)) -> f32 {
        let pl = &self.agents[c].player;
        if pl.left_foot == 0 && pl.right_foot == 0 {
            // Feet unknown (an old save): a typical player.
            return 1.0;
        }
        let (l, r) = (pl.foot(true), pl.foot(false));
        let w = self.weak_share_at(c, at);
        (1.0 - w) * Self::foot_error(l.max(r)) + w * Self::foot_error(l.min(r))
    }

    /// Picks the foot for a kick about to be struck and gives its spread.
    pub(super) fn strike_foot(&mut self, c: usize) -> f32 {
        let pl = &self.agents[c].player;
        if pl.left_foot == 0 && pl.right_foot == 0 {
            return 1.0;
        }
        let (l, r) = (pl.foot(true), pl.foot(false));
        let w = self.weak_share(c);
        let weak = w > 0.0 && self.rng.chance(f64::from(w));
        let left = (l >= r) != weak;
        self.strike_left = Some(left);
        Self::foot_error(if left { l } else { r })
    }

    /// How well a carrier reads his chance with his feet (1 for a typical
    /// player, less for one stuck on his weaker foot).
    fn foot_factor(&self, c: usize) -> f32 {
        1.0 / self.foot_cost(c)
    }

    /// The side's target man for the keeper's long balls: a target forward
    /// first, else the best in the air up front, far enough away.
    fn target_man(&self, keeper: usize) -> Option<usize> {
        let team = self.agents[keeper].team;
        let p = self.pos(keeper);
        self.on_pitch(team)
            .into_iter()
            .filter(|&m| m != keeper && matches!(self.agents[m].slot.position, ST | LW | RW | AM) && dist(p, self.pos(m)) > 25.0)
            .max_by(|&a, &b| {
                let score = |m: usize| {
                    let role = self.agents[m].plan.role;
                    let tf = if matches!(role, Role::TargetForward | Role::WideTargetForward) { 2.0 } else { 0.0 };
                    tf + if self.beh(m).hold_up { 1.0 } else { 0.0 } + self.aerial(m)
                };
                score(a).total_cmp(&score(b))
            })
    }

    /// A teammate in space for a quick throw: as far forward as a throw
    /// reaches, nobody close to him.
    fn quick_throw_target(&self, keeper: usize) -> Option<usize> {
        let team = self.agents[keeper].team;
        let p = self.pos(keeper);
        // A strong, accurate thrower reaches further.
        let throw_reach = 0.72 + 0.35 * self.attr_or(keeper, |a| a.throwing, |a| a.kicking);
        self.on_pitch(team)
            .into_iter()
            .filter(|&m| m != keeper && (10.0..=QUICK_THROW_REACH() * throw_reach).contains(&dist(p, self.pos(m))) && self.pressure(m, 6.0) < 0.35)
            .max_by(|&a, &b| {
                let v = |m: usize| self.to_frac(team, self.agents[m].x) + 0.15 * (self.y_frac(team, self.agents[m].y) - 0.5).abs();
                v(a).total_cmp(&v(b))
            })
    }

    /// How likely a keeper told to mix his distribution is to send a goal
    /// kick long: more for a direct side or against a high press, less for
    /// one that builds from the back.
    fn goal_kick_long(&self, team: usize) -> f32 {
        let instr = self.instr(team);
        let directness = f32::from(instr.directness) / 100.0;
        let press = f32::from(self.instr(1 - team).pressing) / 100.0;
        let mut p = GOAL_KICK_LONG() + 0.35 * (directness - 0.5) + 0.3 * (press - 0.5);
        p += match instr.build_up {
            BuildUp::PlayThrough => -0.2,
            BuildUp::Bypass => 0.25,
            BuildUp::Balanced => 0.0,
        };
        if instr.advanced.keeper_in_build_up {
            p -= 0.15;
        }
        p.clamp(0.05, 0.95)
    }

    /// The keeper's preference for a teammate, from the distribution target.
    fn keeper_target(&self, team: usize, m: usize, progress: f32) -> f32 {
        let pos = self.agents[m].slot.position;
        let yf = self.y_frac(team, self.agents[m].y);
        let hit = match self.instr(team).gk_target {
            GkTarget::Any => return 1.0,
            GkTarget::CentreBacks => pos == CB,
            GkTarget::FullBacks => matches!(pos, LB | RB),
            GkTarget::Flanks => !(0.25..=0.75).contains(&yf) && progress > 0.3,
            GkTarget::Playmaker => self.beh(m).target > 1.2,
            GkTarget::TargetForward => pos == ST && (self.beh(m).hold_up || self.agents[m].plan.role == Role::TargetForward),
            GkTarget::OverDefence => progress > 0.55,
        };
        if hit {
            1.35
        } else {
            0.9
        }
    }

    /// The chance a pass of `d` metres goes astray off the passer's foot.
    /// Along the ground it is a scuffed ball, which he weighs when he picks
    /// the pass (`pass_success`) and which happens when he plays it
    /// (`pass`): it rises with the square of (1.05 - passing), so the best
    /// passers almost never scuff one and the worst often do, and with
    /// length and a man on him. A ball in the air is his reading of its
    /// error in length and line, which `pass` plays out as it flies.
    fn pass_miss(&self, c: usize, d: f32, lofted: bool) -> f32 {
        self.pass_miss_from(c, self.pos(c), d, lofted)
    }

    fn pass_miss_from(&self, c: usize, from: (f32, f32), d: f32, lofted: bool) -> f32 {
        let passing = self.attr(c, |a| if self.agents[c].slot.position == GK { a.kicking } else { a.passing });
        let pressure = self.pressure_at(self.agents[c].team, from, 2.5);
        let foot = self.foot_cost_at(c, from);
        if lofted {
            (d / 60.0).powf(1.6) * (1.1 - 0.8 * passing) * foot + 0.05 * pressure
        } else {
            SCUFF() * (1.05 - passing).max(0.0).powi(2) * ((d / 60.0).powf(1.6) + SCUFF_PRESSURE() * pressure) * foot
        }
    }

    /// Chance a pass reaches the receiver and he has it, and the likeliest
    /// interceptor. A ball in the air that he only gets a head or a toe to
    /// is a loose ball: `decide` prices it as one (`SECOND_BALL`).
    fn pass_success(&self, c: usize, m: usize, target: (f32, f32)) -> (f32, Option<usize>) {
        self.pass_success_from(c, self.pos(c), m, target)
    }

    // For a possible second pass, judge the whole lane from the point
    // of reception. The receiver may still be moving into that space.
    fn pass_success_from(&self, c: usize, from: (f32, f32), m: usize, target: (f32, f32)) -> (f32, Option<usize>) {
        let read = self.pass_read(c, from, m, target);
        (read.odds, read.rival)
    }

    /// `pass_success_from`, with the chance of the second ball.
    fn pass_read(&self, c: usize, from: (f32, f32), m: usize, target: (f32, f32)) -> PassRead {
        self.pass_read_timed(c, from, m, target, false)
    }

    /// `pass_read`, or with `timed` the same pass held until the receiver
    /// is there to meet it, so that he has no race to win for it.
    fn pass_read_timed(&self, c: usize, from: (f32, f32), m: usize, target: (f32, f32), timed: bool) -> PassRead {
        let team = self.agents[c].team;
        let d = dist(from, target);
        let long = d > 30.0;
        let mut worst: (f32, Option<usize>) = (0.0, None);
        // A ground pass is cut out by anyone who can get to its line before
        // the ball does; a lofted one only where it comes down.
        let lofted = self.pass_lofted(team, from, target, self.agents[m].slot.position == GK);
        let miss = self.pass_miss_from(c, from, d, lofted) + self.weather_pass_penalty(long);
        if lofted && !self.throw {
            let air = self.air_ball(m, from, target, miss);
            return PassRead { odds: air.clean, rival: air.rival, second: Some(air.second) };
        }
        let mut keep = 1.0 - miss.clamp(0.01, 0.8);
        // A ball into space has to be weighted for the runner to reach it.
        if self.instr(team).reception == Reception::Space {
            keep *= 0.95;
        }
        if lofted {
            // A ball in the air is anybody's: it has to be clipped over a
            // man, or it drops into a duel.
            keep *= if long { LONG_BALL() } else { LOFT_READ() };
        }
        for o in self.on_pitch(1 - team) {
            let op = self.pos(o);
            let p = if lofted {
                let (lane, t) = segment_distance(op, from, target);
                let reach = 1.4 + 1.8 * (d * t / 20.0);
                if lane < reach && t > 0.7 {
                    let anticipation = 0.6 + 0.5 * TYPICAL_READ;
                    (1.0 - lane / reach) * INTERCEPT() * anticipation * 0.75
                } else {
                    0.0
                }
            } else {
                let sp = self.max_speed(o) * 0.9;
                // He sees where the man stands and which way he is moving,
                // not how sharp he is: he gives every defender a typical
                // reaction (`react_delay` of a typical reader), and the
                // man's own reading of the game shows only in what he
                // really does.
                let read = TYPICAL_READ;
                let lapse = 0.15 * (0.6 - self.attr(o, |a| a.concentration)).max(0.0) * (self.clock / (90.0 * 60.0)).min(1.2);
                let react = (0.39 + lapse).max(0.15);
                let mut margin = f32::MAX;
                // The ball's own time to each point of its way, as it
                // will really roll (it was once read at a pace no pass of
                // his has, so he saw lanes as shut sooner than they shut).
                for s in [0.15f32, 0.3, 0.45, 0.6, 0.75, 0.9] {
                    let at = (from.0 + (target.0 - from.0) * s, from.1 + (target.1 - from.1) * s);
                    margin = margin.min(react + (dist(op, at) - 0.9).max(0.0) / sp - self.ground_time_to(team, d, d * s));
                }
                // A man standing right in the way simply blocks it.
                let (lane, t) = segment_distance(op, from, target);
                if lane < 0.6 && t > 0.0 && dist(op, from) < 3.5 {
                    0.85
                } else {
                    clamp01(0.5 - 1.5 * margin) * INTERCEPT_GROUND() * (0.8 + 0.2 * read)
                }
            };
            if p > 0.0 {
                keep *= 1.0 - p.min(0.97);
                if p > worst.0 {
                    worst = (p, Some(o));
                }
            }
        }
        // A ball into space is a race: if a defender will get to it before
        // the receiver, it is his.
        if !timed && dist(target, self.pos(m)) > RACE_LEAD() {
            let margin = self.race_margin(m, from, target);
            let lose = clamp01(0.5 - margin / 0.5) * RACE_READ();
            keep *= 1.0 - lose.min(0.95);
        }
        // Opponents close to the receiver contest the ball on arrival.
        let receiver_skill = 0.5 * self.attr(m, |a| a.first_touch) + 0.3 * self.phys_attr(m, |a| a.strength) + 0.2 * self.attr(m, |a| a.composure);
        for o in self.on_pitch(1 - team) {
            let dd = dist(self.pos(o), target);
            if dd < 4.0 {
                let p = (1.0 - dd / 4.0) * (CONTEST() + 0.1 - 0.3 * receiver_skill) * if long { 1.3 } else { 1.0 };
                keep *= 1.0 - p.clamp(0.0, 0.6);
                if p > worst.0 {
                    worst = (p, Some(o));
                }
            }
        }
        PassRead { odds: clamp01(keep), rival: worst.1, second: None }
    }

    /// Analysis of a pass, and a third-man run when the team plays them.
    fn note_pass(&mut self, c: usize, m: usize, target: (f32, f32)) {
        let team = self.agents[c].team;
        let from = self.pos(c);
        let (ff, fy) = self.frame(team, from);
        let (tf, ty) = self.frame(team, target);
        if ff < 0.6 {
            self.an.teams[team].build_passes += 1;
        }
        let progress = tf - ff;
        let dir = if progress > 0.04 {
            0
        } else if progress < -0.04 {
            2
        } else {
            1
        };
        let ta = &mut self.an.teams[team];
        ta.directions[dir] += 1;
        if (ty - fy).abs() > 0.5 && dist(from, target) > 30.0 {
            ta.switches += 1;
        }
        let id = self.agents[c].player.id;
        self.an.player(id, team as u8).passes += 1;
        if progress > 0.12 && tf > self.offside_line(team) {
            self.an.teams[team].through_balls += 1;
        }
        if ff > 0.88 && tf < ff && !(0.25..=0.75).contains(&fy) && (0.3..=0.7).contains(&ty) && dist(target, self.goal_centre(team)) < 16.0 {
            self.an.teams[team].cutbacks += 1;
        }
        // A lay-off: someone runs beyond for the return.
        let short = dist(from, target) < 20.0 && (0.3..0.8).contains(&ff);
        let team_runs = self.instr(team).advanced.third_man_runs;
        if short && self.runner[team].is_none_or(|(_, until)| self.clock >= until) {
            let mates = self.on_pitch(team);
            let eligible = |r: usize| {
                r != c && r != m && self.agents[r].busy <= 0.0 && self.agents[r].slot.position != GK && !self.covering_attack(r)
            };
            let marked = mates
                .iter()
                .copied()
                .filter(|&r| eligible(r) && self.beh(r).third_man)
                .filter(|&r| self.to_frac(team, self.agents[r].x) < tf + 0.12)
                .max_by(|&a, &b| self.agents[a].slot.x.total_cmp(&self.agents[b].slot.x));
            let pick = marked.or_else(|| {
                if !team_runs {
                    return None;
                }
                mates
                    .iter()
                    .copied()
                    .filter(|&r| eligible(r) && matches!(self.agents[r].slot.position, CM | AM | LW | RW | ST))
                    .filter(|&r| self.to_frac(team, self.agents[r].x) < tf + 0.12)
                    .max_by(|&a, &b| self.attr(a, |x| x.off_ball).total_cmp(&self.attr(b, |x| x.off_ball)))
            });
            if let Some(r) = pick {
                self.runner[team] = Some((r, self.clock + 5.0));
            }
        }
    }

    fn cross_accuracy(&self, c: usize) -> f32 {
        let team = self.agents[c].team;
        let mut accuracy = 0.35 + 0.55 * self.attr(c, |a| a.crossing) - self.weather_pass_penalty(true);
        match self.instr(team).patience {
            Patience::EarlyCrosses => accuracy -= 0.05,
            Patience::WorkIntoBox => accuracy += 0.05,
            Patience::Standard => {}
        }
        match self.instr(team).cross_style {
            CrossStyle::Floated => accuracy += 0.03,
            CrossStyle::Whipped => accuracy -= 0.02,
            _ => {}
        }
        match self.instr(1 - team).cross_engagement {
            CrossEngagement::Stop => accuracy -= 0.05,
            CrossEngagement::Invite => accuracy += 0.03,
            CrossEngagement::Balanced => {}
        }
        accuracy
    }

    fn cross_speed(&self, team: usize) -> f32 {
        match self.instr(team).cross_style {
            CrossStyle::Floated => 15.0,
            CrossStyle::Whipped => 22.0,
            _ => 18.0,
        }
    }

    fn aerial(&self, i: usize) -> f32 {
        let h = (f32::from(self.agents[i].player.height_cm) - 170.0) / 30.0;
        0.45 * self.attr(i, |a| a.heading) + 0.35 * self.phys_attr(i, |a| a.jumping) + 0.2 * clamp01(h)
    }

    // ----- defending ------------------------------------------------------------

    /// Tackle-attempt and foul multipliers for a defender, from their role,
    /// instructions, the team's tackling instruction and touchline shouts.
    fn tackle_lean(&self, o: usize) -> (f32, f32) {
        let team = self.agents[o].team;
        let b = self.beh(o).tackle;
        let (mut t, mut f) = match self.instr(team).tackling {
            Tackling::Normal => (1.0, 1.0),
            Tackling::StayOnFeet => (0.7, 0.6),
            Tackling::GetStuckIn => (1.3, 1.4),
        };
        t *= b;
        f *= if b > 1.0 { 1.0 + (b - 1.0) * 0.8 } else { b };
        let fire = self.fire[team];
        if fire != 0.0 {
            t *= 1.0 + FIRE_TACKLES() * fire;
            f *= 1.0 + FIRE_FOULS() * fire;
        }
        (t, f)
    }

    /// The on-pitch agent for a chosen set-piece taker.
    fn designated(&self, team: usize, id: Option<Id>) -> Option<usize> {
        let id = id?;
        self.on_pitch(team).into_iter().find(|&i| self.agents[i].player.id == id)
    }

    fn book(&mut self, i: usize) {
        let team = self.agents[i].team;
        let id = self.agents[i].player.id;
        self.agents[i].yellow += 1;
        self.stats[team].yellow += 1;
        self.agents[i].stats.rating -= BOOKING_RATING();
        self.push_event(team as u8, EventKind::Yellow { player: id });
        if self.agents[i].yellow >= 2 {
            self.send_off(i);
        } else {
            self.pds_booked(i);
        }
    }

    fn send_off(&mut self, i: usize) {
        let team = self.agents[i].team;
        self.stats[team].red += 1;
        self.agents[i].stats.red = true;
        self.agents[i].stats.rating -= 1.5;
        self.last_big = self.clock;
        self.agents[i].on_pitch = false;
        self.agents[i].minutes_to = Some(self.clock);
        self.walk_off(i);
        let id = self.agents[i].player.id;
        self.push_event(team as u8, EventKind::Red { player: id });
        if self.manual.iter().any(|&m| m) {
            self.halt = Some(Incident { kind: IncidentKind::Red, team: team as u8, player: id });
        }
        if self.ball == Ball::Held(i) {
            self.drop_ball();
        }
        if !self.manual[team] && self.agents[i].slot.position != GK {
            self.ai_after_red(team, i);
        }
        if self.agents[i].slot.position == GK {
            // Somebody has to go in goal: the manager's call on a human
            // side (the assistant's after a moment), at once on an AI side.
            if self.manual[team] {
                self.pending_keeper[team] = Some(self.clock + INJURY_GRACE());
            } else {
                self.ensure_keeper(team);
            }
        }
    }

    /// A player leaving the pitch walks to the nearest touchline, so the
    /// viewer can still show him (the card, the stretcher) as he goes.
    fn walk_off(&mut self, i: usize) {
        let w = self.width();
        let a = &mut self.agents[i];
        let y = if a.y < w / 2.0 { -1.5 } else { w + 1.5 };
        a.exit_to = (a.x, y);
        a.exit_until = self.clock + 10.0;
        a.vx = 0.0;
        a.vy = 0.0;
    }

    /// A side with nobody in goal puts somebody there: a keeper already on
    /// the pitch (one just sent on), else the bench keeper for the most
    /// attacking outfielder while there are changes left, else the
    /// outfielder best suited to it.
    fn ensure_keeper(&mut self, team: usize) {
        if self.keeper(team).is_some() {
            self.pending_keeper[team] = None;
            return;
        }
        let on = self.on_pitch(team);
        if on.is_empty() {
            return;
        }
        let Some(k) = self.sheets[team].slots.iter().position(|s| s.position == GK) else { return };
        let gk_slot = self.sheets[team].slots[k];
        let gk_oop = self.sheets[team].oop_slot(k);
        let mut pick = on.iter().copied().find(|&j| self.agents[j].player.natural_position == GK);
        if pick.is_none() && self.subs_used[team] < MAX_SUBS() {
            let used: Vec<Id> = self.agents.iter().filter(|a| a.team == team).map(|a| a.player.id).collect();
            let bench_gk = self.sheets[team].bench.iter().find(|p| !used.contains(&p.id) && p.natural_position == GK).cloned();
            if let Some(new) = bench_gk {
                // Off goes the most attacking outfielder.
                let off = on.iter().copied().max_by(|&a, &b| self.agents[a].slot.x.total_cmp(&self.agents[b].slot.x).then(b.cmp(&a)));
                if let Some(f) = off {
                    self.bring_on(f, new);
                    pick = Some(f);
                }
            }
        }
        let j = pick.or_else(|| {
            on.iter().copied().max_by(|&a, &b| {
                let suit = |e: &Self, x: usize| {
                    e.attr(x, |t| t.handling) + e.attr(x, |t| t.reflexes) + 0.5 * e.attr(x, |t| t.aerial_reach) + (f32::from(e.agents[x].player.height_cm) - 175.0) / 40.0
                };
                suit(self, a).total_cmp(&suit(self, b)).then(b.cmp(&a))
            })
        });
        let Some(j) = j else { return };
        let a = &mut self.agents[j];
        a.slot = gk_slot;
        a.oop_slot = gk_oop;
        a.plan = SlotPlan::default_for(GK);
        a.behaviour = behaviour_for(&a.player, GK, GK, &a.plan);
        self.pending_keeper[team] = None;
        self.plan_now = true;
        let id = self.agents[j].player.id;
        let name = self.agents[j].player.name.clone();
        let text = if self.agents[j].player.natural_position == GK {
            format!("{name} goes in goal.")
        } else {
            format!("No keeper left: {name} pulls on the gloves.")
        };
        let _ = id;
        self.push_note(team, NoteKind::Tactical { text });
    }

    /// The ball is left where it is, for anyone.
    fn drop_ball(&mut self) {
        self.ball = Ball::Free;
        self.bspin = Default::default();
        self.bvx = 0.0;
        self.bvy = 0.0;
        self.bvz = 0.0;
        self.kick.kind = KickKind::Touch;
        self.kick.settled = true;
        self.kick.offside = 0;
        self.kick.tight = 0;
        self.kick.held = 0;
        self.kick.to = None;
        self.kick.from_throw = false;
        self.kick.headed = false;
        self.guard = None;
        self.dead_ball = false;
        self.throw = false;
        self.headed_kick = false;
        self.restart_taker = None;
        self.path = self.body().path(2.0, 1.0, 0.1);
        self.path_at = self.clock;
        self.plan_now = true;
    }

    fn maybe_injure(&mut self, i: usize, base: f32) {
        if !self.agents[i].on_pitch || self.agents[i].stats.injury_days.is_some() {
            return;
        }
        let prone = f32::from(self.agents[i].player.injury_proneness) / 100.0;
        let ground = (1.0 + PITCH_INJURY() * self.pitch_gap()).max(0.5);
        let od_risk = if self.agents[i].overdrafting && energy::OVERDRAFT() > 0.0 {
            1.0 + energy::OVERDRAFT() * (energy::OVERDRAFT_INJURY_MULT() - 1.0)
        } else {
            1.0
        };
        let chance = base
            * (injury_risk::PRONE_BASE() + prone)
            * (injury_risk::TIRED_BASE() - injury_risk::TIRED_ENERGY() * self.agents[i].fitness)
            * ground
            * od_risk;
        if self.rng.chance(f64::from(chance)) {
            let days = injury_days(self.rng.f64());
            self.agents[i].stats.injury_days = Some(days);
            let id = self.agents[i].player.id;
            let team = self.agents[i].team;
            self.push_event(team as u8, EventKind::Injury { player: id });
            if self.manual[team] && !self.bench_treats_injuries(team) {
                // The manager decides; until then the player carries on, hurt.
                self.agents[i].fitness *= 0.5;
                self.agents[i].burst = (self.agents[i].burst * 0.5).min(energy_cap(self.agents[i].fitness));
                self.pending_injury.push((i, self.clock + INJURY_GRACE()));
                self.halt = Some(Incident { kind: IncidentKind::Injury, team: team as u8, player: id });
            } else if !self.substitute(i) {
                // No substitutes left: the injured player limps on at half fitness.
                self.agents[i].fitness *= 0.5;
                self.agents[i].burst = (self.agents[i].burst * 0.5).min(energy_cap(self.agents[i].fitness));
            }
        }
    }

    // ----- movement -------------------------------------------------------------

    /// The opponent a player has been told to man-mark, if on the pitch.
    fn mark_target(&self, i: usize) -> Option<usize> {
        let b = self.beh(i);
        if b.mark_player.is_none() && b.mark_position.is_none() {
            if !b.shadow_playmaker {
                return None;
            }
            // Their playmaker: the central player the team looks for most.
            let team = self.agents[i].team;
            return self
                .on_pitch(1 - team)
                .into_iter()
                .filter(|&o| matches!(self.agents[o].slot.position, DM | CM | AM))
                .max_by(|&a, &b| self.beh(a).target.total_cmp(&self.beh(b).target).then(self.attr(a, |x| x.vision).total_cmp(&self.attr(b, |x| x.vision))));
        }
        let team = self.agents[i].team;
        let opps = self.on_pitch(1 - team);
        if let Some(id) = b.mark_player {
            if let Some(&o) = opps.iter().find(|&&o| self.agents[o].player.id == id) {
                return Some(o);
            }
        }
        let pos = b.mark_position?;
        let me = self.pos(i);
        opps.into_iter().filter(|&o| self.agents[o].slot.position == pos).min_by(|&a, &b| dist(self.pos(a), me).total_cmp(&dist(self.pos(b), me)))
    }

    /// The midfielder who drops between the centre-backs: the deepest
    /// defensive midfielder, else the deepest central one.
    fn is_dropping_midfielder(&self, i: usize) -> bool {
        let team = self.agents[i].team;
        let pick = |pos: Position| {
            self.on_pitch(team)
                .into_iter()
                .filter(|&j| self.agents[j].slot.position == pos)
                .min_by(|&a, &b| self.agents[a].slot.x.total_cmp(&self.agents[b].slot.x).then(a.cmp(&b)))
        };
        pick(DM).or_else(|| pick(CM)) == Some(i)
    }

    /// Whether a player is one of the `n` deepest outfielders of the shape.
    fn in_rest_defence(&self, i: usize, n: u8) -> bool {
        let team = self.agents[i].team;
        let me = (self.agents[i].slot.x, i);
        let deeper =
            self.on_pitch(team).into_iter().filter(|&j| j != i && self.agents[j].slot.position != GK).filter(|&j| (self.agents[j].slot.x, j) < me).count();
        deeper < usize::from(n)
    }

    /// How far a defending side's back line steps up (+) or drops off (-)
    /// from where the ball's position puts it, as a share of the pitch.
    /// With nobody closing down the man on the ball, facing their goal with
    /// the ball in front of them, they drop off to take away the space in
    /// behind, more against a passer who can find it. Once he is closed
    /// down, turned away from their goal or has just had it played back,
    /// they step up together and squeeze the space between the lines.
    fn line_shift(&self, def: usize) -> f32 {
        let Ball::Held(c) = self.ball else { return 0.0 };
        if self.agents[c].team == def || self.agents[c].slot.position == GK {
            return 0.0;
        }
        let l = self.length();
        let ball = self.to_frac(def, self.agents[c].x);
        if ball > 0.7 {
            return 0.0;
        }
        // His speed towards our goal: running away from it, his back is to it.
        let towards = if self.attack_goal_x(1 - def) > self.agents[c].x { self.agents[c].vx } else { -self.agents[c].vx };
        let turned = towards < -1.0;
        let fresh = self.clock - self.received_at;
        let back = self.received_back && fresh < 2.5;
        let free = (1.0 - self.pressure(c, 4.0)).clamp(0.0, 1.0);
        let (mut drop, mut step) = (LINE_DROP(), LINE_STEP());
        match self.instr(def).line_behaviour {
            LineBehaviour::StepUp => {
                drop *= 0.6;
                step *= 1.4;
            }
            LineBehaviour::DropOff => {
                drop *= 1.3;
                step *= 0.6;
            }
            LineBehaviour::Balanced => {}
        }
        let shift = if turned || back {
            step
        } else {
            let eye = self.attr(c, |a| a.passing).max(self.attr(c, |a| a.vision));
            step * (1.0 - free) - drop * free * (0.5 + 0.5 * eye)
        };
        shift / l
    }

    /// Where play is for `team` defending: the ball, or once they have
    /// read a pass from the other side, where it is going. They move with
    /// the pass rather than wait for it to arrive.
    pub(super) fn def_ref(&self, team: usize) -> (f32, f32) {
        let play = self.ref_point();
        if self.ball != Ball::Free || self.kick.team == team || self.kick.kind != KickKind::Pass {
            return play;
        }
        let w = ((self.clock - self.kick.at - 0.25) / 0.35).clamp(0.0, 1.0);
        let t = self.kick.target;
        (play.0 + (t.0 - play.0) * w, play.1 + (t.1 - play.1) * w)
    }

    /// Whether an outfielder out of possession defends in the midfield
    /// line: everyone between the back line and the centre-forwards, and a
    /// winger up front once the ball is in his own third.
    fn in_midfield(&self, i: usize, slot_x: f32, ball: f32) -> bool {
        let pos = self.agents[i].slot.position;
        !matches!(pos, GK | CB | LB | RB | ST) && (slot_x < 0.6 || ball < 0.33)
    }

    /// Brings a midfielder's spot `p` goal-side of the ball for `team`
    /// defending: in its own half no further from the middle of its goal
    /// than the ball is, less GOAL_SIDE metres. Up to the halfway line and
    /// past it the limit eases off until he may stand level with the ball.
    /// He never comes back past a few yards in front of the back line.
    pub(super) fn goal_side(&self, team: usize, p: (f32, f32)) -> (f32, f32) {
        let own = self.goal_centre(1 - team);
        let ball = self.def_ref(team);
        let frac = self.to_frac(team, ball.0);
        let t = ((frac - 0.45) / 0.15).clamp(0.0, 1.0);
        if t >= 1.0 {
            return p;
        }
        let floor = (self.hold_line(frac) * self.length() + LINE_GAP_MIN()).max(8.0);
        let r = (dist(ball, own) - GOAL_SIDE() + (GOAL_SIDE() + 3.0) * t).max(floor);
        let d = dist(p, own);
        let mut q = if d > r { (own.0 + (p.0 - own.0) * r / d, own.1 + (p.1 - own.1) * r / d) } else { p };
        let deep = self.to_frac(team, q.0) * self.length();
        if deep < floor {
            q.0 = self.to_x(team, floor / self.length());
        }
        q
    }

    /// How deep the back line holds, as a share of the pitch from its goal
    /// line, with the ball `ball` from it: around the box the line holds
    /// about level with the penalty spot, and comes back towards the goal
    /// only as the ball does.
    fn hold_line(&self, ball: f32) -> f32 {
        let l = self.length();
        (HOLD_LINE() * ball * l).clamp(4.5, 14.0) / l
    }

    /// How deep a centre-forward holds when his side defends deep, as a
    /// share of the pitch from his own goal line.
    fn forward_hold(&self, i: usize) -> f32 {
        let team = self.agents[i].team;
        let instr = self.instr(team);
        let mentality = f32::from(instr.mentality) / 100.0;
        let line = f32::from(instr.line_height) / 100.0;
        (FORWARD_HOLD() + 0.12 * (mentality - 0.5) + 0.05 * (line - 0.5) + self.beh(i).defend_x).clamp(0.2, 0.5)
    }

    /// Where a player wants to stand, from their slot, the ball and tactics.
    fn shape_target(&self, i: usize, in_possession: bool) -> (f32, f32) {
        let team = self.agents[i].team;
        // The shape shifts from one formation to the other over a few
        // seconds after the ball changes hands.
        let (ip, oop) = (self.agents[i].slot, self.agents[i].oop_slot);
        let slot = if ip == oop {
            ip
        } else {
            let (from, to, since) = if in_possession { (oop, ip, self.since_won(team)) } else { (ip, oop, self.since_won(1 - team)) };
            let w = (since / SHAPE_SHIFT()).clamp(0.0, 1.0);
            Slot { position: ip.position, x: from.x + (to.x - from.x) * w, y: from.y + (to.y - from.y) * w }
        };
        let instr = self.instr(team);
        let mentality = f32::from(instr.mentality) / 100.0;
        let line = f32::from(instr.line_height) / 100.0;
        let width = f32::from(instr.width) / 100.0;
        let play = if in_possession { self.ref_point() } else { self.def_ref(team) };
        let ball_frac = self.to_frac(team, play.0);
        let ball_yfrac = if team == 0 { play.1 / self.width() } else { 1.0 - play.1 / self.width() };

        let b = self.beh(i);
        let adv = &instr.advanced;
        let pos = slot.position;
        let wide_ball = (ball_yfrac - 0.5).abs() > 0.28;
        // Covering for a full-back caught upfield: take their spot.
        let mut slot = slot;
        if !in_possession && b.cover_full_back && self.since_won(1 - team) < 8.0 {
            let side = if slot.y < 0.5 { LB } else { RB };
            if let Some(fb) = self.on_pitch(team).into_iter().find(|&j| j != i && self.agents[j].slot.position == side) {
                if self.to_frac(team, self.agents[fb].x) > ball_frac + 0.05 {
                    let fs = self.agents[fb].oop_slot;
                    slot = Slot { position: slot.position, x: fs.x, y: fs.y };
                }
            }
        }
        // Distance between the lines out of possession.
        let sx = if !in_possession && adv.vertical_compactness != 0 && pos != GK {
            0.32 + (slot.x - 0.32) * (1.0 - 0.1 * f32::from(adv.vertical_compactness))
        } else {
            slot.x
        };
        let mut fx = if in_possession {
            slot.x + (ball_frac - 0.5) * 0.55 + 0.1 + 0.14 * (mentality - 0.5)
        } else {
            sx * 0.9 + (ball_frac - 0.5) * 0.45 + 0.06 + 0.1 * (line - 0.5)
        };
        let mut runs = b.runs;
        if in_possession && slot.position != GK {
            if b.advance != 0.0 {
                fx += b.advance;
            }
            let full_back = matches!(slot.position, LB | RB);
            let right = slot.position == RB;
            if full_back && instr.overlaps(right) {
                fx += 0.06;
                runs += 0.5;
            } else if full_back && instr.underlaps(right) {
                fx += 0.05;
                runs += 0.4;
            }
            if self.since_won(team) < 6.0 {
                match instr.on_win {
                    OnWin::Counter => runs = runs * 1.5 + if matches!(slot.position, CM | AM | LW | RW | ST) { 0.3 } else { 0.0 },
                    OnWin::HoldShape => runs *= 0.6,
                    OnWin::Balanced => {}
                }
            }
        } else if slot.position != GK {
            if b.defend_x != 0.0 {
                fx += b.defend_x;
            }
            if instr.engagement != 50 {
                fx += 0.12 * (f32::from(instr.engagement) / 100.0 - 0.5);
            }
            match instr.line_behaviour {
                LineBehaviour::StepUp if matches!(slot.position, CB | LB | RB) && ball_frac > 0.35 => fx += 0.025,
                LineBehaviour::DropOff if matches!(slot.position, CB | LB | RB) && ball_frac > 0.3 => fx -= 0.03,
                _ => {}
            }
            // The back line moves as one with the pressure on the ball, and
            // the midfield goes with it to keep the space between them.
            let unit = match pos {
                CB | LB | RB => 1.0,
                DM => 0.7,
                CM => 0.5,
                _ => 0.0,
            };
            if unit > 0.0 {
                let shift = self.line_shift(team) * unit;
                fx = if shift < 0.0 { (fx + shift).max(fx.min(0.1)) } else { (fx + shift).min((ball_frac - 4.0 / self.length()).max(fx)) };
            }
            // Pressing the keeper's short options: the front players push up
            // onto the defenders.
            if instr.prevent_short_gk && matches!(slot.position, ST | LW | RW | AM) {
                if let Ball::Held(c) = self.ball {
                    if self.agents[c].team != team && self.agents[c].slot.position == GK {
                        fx += 0.15;
                    }
                }
            }
            if instr.on_loss == OnLoss::Regroup && self.just_lost(team) {
                fx -= 0.04;
            }
            if adv.defend_zone == DefendZone::Box && matches!(pos, CB | LB | RB | DM) && ball_frac < 0.5 {
                fx -= 0.015;
            }
        }
        // Rest defence: the deepest players stay behind the ball.
        let hold_back = in_possession && pos != GK && (b.stay_back || (adv.rest_defence > 0 && self.in_rest_defence(i, adv.rest_defence)));
        if hold_back {
            runs = 0.0;
        }
        let dropping = in_possession && adv.drop_midfielder && ball_frac < 0.45 && matches!(pos, DM | CM) && self.is_dropping_midfielder(i);
        let third_man = in_possession && self.runner[team].is_some_and(|(r, until)| r == i && self.clock < until);
        if in_possession && pos != GK {
            if third_man {
                fx += 0.12;
                runs += 0.5;
            }
            if adv.late_runs && matches!(pos, CM | AM) {
                if ball_frac > 0.72 && wide_ball {
                    fx = fx.max(0.82);
                } else if ball_frac < 0.6 {
                    fx -= 0.03;
                }
            }
            if ball_frac > 0.7 && wide_ball {
                match adv.box_presence {
                    Amount::More if matches!(pos, ST | LW | RW | AM) => fx += 0.04,
                    Amount::Less if matches!(pos, LW | RW | AM | CM) => fx -= 0.04,
                    _ => {}
                }
            }
            if dropping {
                fx = (0.17 + (ball_frac - 0.5) * 0.3).max(self.drop_floor(team));
                runs = 0.0;
            }
            if b.weak_side && (slot.y - 0.5) * (ball_yfrac - 0.5) < 0.0 && (ball_yfrac - 0.5).abs() > 0.15 {
                fx += 0.03;
            }
        }
        if in_possession && runs > 0.0 {
            // Forward runs, staggered between players.
            let phase = (self.clock * 0.35 + i as f32 * 1.7).sin();
            fx += (0.05 + 0.05 * phase * self.attr(i, |a| a.off_ball)) * runs;
        }
        let mut roam = b.roam;
        if instr.creative_freedom != 50 && !matches!(slot.position, GK | CB) {
            roam += 0.03 * (f32::from(instr.creative_freedom) / 100.0 - 0.5) * 2.0;
        }
        // Players with a mind of their own wander from their instructions.
        let discipline = self.discipline(i);
        if discipline < 0.45 && !matches!(slot.position, GK | CB) {
            roam += 0.05 * (0.45 - discipline) / 0.45;
        }
        let (mut rx, mut ry) = (0.0, 0.0);
        if in_possession && roam > 0.0 {
            rx = roam * (self.clock * 0.21 + i as f32 * 2.3).sin();
            ry = roam * 1.5 * (self.clock * 0.17 + i as f32 * 1.1).cos();
            fx += rx;
        }
        // Building from the back with the ball out on the other flank, the
        // far full-back gets up level with it, an outlet for the switch,
        // instead of hanging back on his own box.
        // However deep the ball, the side that has it does not line up on
        // its own goal line: the shape's slide with the ball stops short of
        // it, so the man on the ball has someone further up to find.
        if in_possession && pos != GK {
            fx = fx.max(POSS_FLOOR());
        }
        if in_possession && ball_frac < 0.5 && matches!(pos, LB | RB) && !hold_back && (slot.y - 0.5) * (ball_yfrac - 0.5) < 0.0 && (ball_yfrac - 0.5).abs() > 0.15 {
            fx = fx.max(ball_frac);
        }
        // Further up, the full-back on the ball's side follows the play up
        // his flank, near enough to be used and to go past the man on it.
        if in_possession && matches!(pos, LB | RB) && !hold_back && (slot.y - 0.5) * (ball_yfrac - 0.5) > 0.0 && (ball_yfrac - 0.5).abs() > 0.15 {
            fx = fx.max(ball_frac - FULL_BACK_FOLLOW() / self.length());
        }
        if in_possession && slot.position != GK {
            if let Some(z) = b.zone {
                fx = fx.clamp(z.x0, z.x1);
            }
            // Stay onside: no further forward than the second-last defender
            // unless the ball is already beyond that line.
            let line = self.offside_line(team).max(ball_frac);
            // Only the front line plays on the last defender; midfielders,
            // the No. 10 included, arrive a few yards behind it.
            let behind = if matches!(slot.position, ST | LW | RW) { 0.01 } else { 0.07 };
            fx = fx.min(line - behind);
            if b.max_x < 1.0 {
                fx = fx.min(b.max_x.max(ball_frac - 0.15));
            }
            if hold_back {
                fx = fx.min((ball_frac - 0.12).max(0.15));
            }
        }
        let mut fy = if in_possession {
            // Building from the back the centre-backs and the holding
            // midfielders slide across with the ball as a unit, so the far
            // centre-back stays within a pass of his partner.
            let slide = if ball_frac < 0.5 && matches!(pos, CB | DM) && !dropping { BUILD_SLIDE() } else { 0.0 };
            0.5 + (slot.y - 0.5) * (0.8 + 0.5 * width) + (ball_yfrac - 0.5) * (0.2 + slide)
        } else {
            // Compactness across the pitch.
            let c = f32::from(adv.compactness);
            let mut spread = 0.72 * (1.0 - 0.15 * c);
            if adv.defend_zone == DefendZone::Centre {
                spread *= 0.9;
            }
            spread *= 1.0 - BOX_NARROW() * ((0.36 - ball_frac) / 0.2).clamp(0.0, 1.0);
            let mut oy = 0.5 + (slot.y - 0.5) * spread + (ball_yfrac - 0.5) * 0.38 * (1.0 + 0.25 * c);
            if adv.defensive_width != 0 && matches!(pos, CB | LB | RB) {
                oy = 0.5 + (oy - 0.5) * (1.0 + 0.06 * f32::from(adv.defensive_width));
            }
            if adv.defend_zone == DefendZone::Flanks && (slot.y - 0.5).abs() > 0.3 {
                oy += 0.02 * (slot.y - 0.5).signum();
            }
            // Painted protect zones pull the shape towards them.
            if pos != GK {
                if let Some((px, py)) = crate::tactics::zones::centroid(&adv.painted.protect) {
                    oy += (py - oy) * crate::tactics::zones::PROTECT_PULL_Y();
                    fx += (px - fx) * crate::tactics::zones::PROTECT_PULL_X();
                }
            }
            oy
        };
        if in_possession && ball_frac > 0.66 && !hold_back && !dropping {
            // Around the box the winger on the far side comes in at the back
            // post, the near one tucks in a little, and the midfielders
            // arrive behind the strikers. When the defence has dropped into
            // its box they follow it in rather than stop on the edge.
            let onside = self.offside_line(team).max(ball_frac) - 0.01;
            let arrive = |back: f32| onside - back / self.length();
            let out = (slot.y - 0.5).signum();
            match pos {
                LW | RW => {
                    let far = (slot.y - 0.5) * (ball_yfrac - 0.5) <= 0.01;
                    if far {
                        fy += (0.5 + out * 0.11 - fy) * 0.85;
                        fx = fx.max(0.88).min(onside);
                    } else if (ball_yfrac - 0.5).abs() < 0.2 {
                        fy += (0.5 + out * 0.2 - fy) * 0.85;
                        fx = fx.max(arrive(ARRIVE_WINGER()).max(0.85)).min(onside);
                    }
                }
                AM => fx = fx.max(arrive(ARRIVE_AM()).max(0.84)).min(onside - 0.02),
                CM if (i % 11) % 2 == 0 => fx = fx.max(arrive(ARRIVE_CM()).max(0.79)).min(onside - 0.05),
                _ => {}
            }
        }
        if in_possession {
            let side = if slot.y < 0.45 {
                -1.0
            } else if slot.y > 0.55 {
                1.0
            } else {
                0.0
            };
            let mut push = b.width;
            if matches!(slot.position, LB | RB) {
                if instr.overlaps(slot.position == RB) {
                    push += 0.05;
                } else if instr.underlaps(slot.position == RB) {
                    push -= 0.12;
                }
            }
            if push != 0.0 {
                fy += push * side;
            }
            if ry != 0.0 {
                fy += ry;
            }
            let _ = rx;
            if b.half_space || (adv.half_spaces && matches!(pos, CM | AM | LW | RW)) {
                let lane = if slot.y < 0.5 { 0.28 } else { 0.72 };
                fy += (lane - fy) * 0.5;
            }
            match adv.overload {
                Overload::Left | Overload::Right => {
                    let toward = if adv.overload == Overload::Left { -1.0 } else { 1.0 };
                    let far_winger = matches!(pos, LW | RW) && (slot.y - 0.5) * toward < -0.2;
                    if matches!(pos, CM | AM | ST | DM) || far_winger {
                        fy += 0.1 * toward;
                    }
                }
                Overload::Centre if matches!(pos, LW | RW) => fy += (0.5 - fy) * 0.25,
                _ => {}
            }
            if ball_frac > 0.7 && wide_ball && adv.box_presence == Amount::More && matches!(pos, ST | LW | RW | AM) {
                fy += (0.5 - fy) * 0.3;
            }
            if b.weak_side && (slot.y - 0.5) * (ball_yfrac - 0.5) < 0.0 && (ball_yfrac - 0.5).abs() > 0.15 {
                fy += 0.06 * (slot.y - 0.5).signum();
            }
            if adv.drop_midfielder && ball_frac < 0.45 {
                if dropping {
                    fy = 0.5;
                } else if pos == CB {
                    fy = 0.5 + (fy - 0.5) * 1.35;
                }
            }
            if let Some(z) = b.zone {
                fy = fy.clamp(z.y0, z.y1);
            }
        } else if b.defend_width != 0.0 {
            let side = if slot.y < 0.45 {
                -1.0
            } else if slot.y > 0.55 {
                1.0
            } else {
                0.0
            };
            fy += b.defend_width * side;
        }
        if slot.position != GK {
            (fx, fy) = self.role_moves(i, in_possession, slot, ball_frac, ball_yfrac, fx, fy);
            // A run the manager drew: head for the spot when its moment comes.
            if in_possession {
                if let Some(run) = b.run.filter(|r| r.on(ball_frac, ball_yfrac, slot.y, self.since_won(team))) {
                    let pull = crate::tactics::custom::RUN_PULL();
                    let onside = self.offside_line(team).max(ball_frac) - 0.01;
                    fx += (run.x.min(onside) - fx) * pull;
                    fy += (run.y - fy) * pull;
                }
            }
        }
        if slot.position == GK {
            let own = self.goal_centre(1 - team);
            let dir_x = if team == 0 { 1.0 } else { -1.0 };
            let mid_y = self.width() / 2.0;
            // Smart 1v1 sweeping: only rush out if attacker is central, close, and genuinely unchallenged.
            if !in_possession {
                if let Ball::Held(c) = self.ball {
                    let cp = self.pos(c);
                    let d = dist(cp, own);
                    let central = (cp.1 - mid_y).abs() < 14.5;
                    // A keeper who rushes out well comes for a man through
                    // on goal from further.
                    let ro = self.attr_or(i, |a| a.rushing_out, |a| a.one_on_ones) - 0.8;
                    let reach = (14.5 + 5.5 * b.sweep.max(-0.4) + 8.0 * ro).clamp(11.0, 21.0);
                    if d < reach && central {
                        let defenders_goal_side = self
                            .on_pitch(team)
                            .into_iter()
                            .filter(|&m| m != i && dist(self.pos(m), own) < d - 1.0 && dist(self.pos(m), cp) < 7.0)
                            .count();
                        if defenders_goal_side == 0 {
                            let rush = ((0.22 + 0.32 * self.attr(i, |a| a.one_on_ones)) * (1.0 - d / reach) + 0.14 + 0.08 * b.sweep).clamp(0.1, 0.58);
                            let rx = own.0 + (cp.0 - own.0) * rush;
                            let ry = (own.1 + (cp.1 - own.1) * rush).clamp(mid_y - 3.6, mid_y + 3.6);
                            return (rx, ry);
                        }
                    }
                }
            }
            // Standard angle-bisector positioning: stay between ball and goal centre,
            // strictly clamped inside the posts (±3.1m) so keepers never wander outside the near post.
            // For a ball in the air into his box, the ball is where it will come down.
            let read = if in_possession { None } else { self.keeper_read(i) };
            let mut play = read.unwrap_or(play);
            // Against a man running with the ball he sets himself for where
            // the shot will come from, a moment ahead, not where it was.
            if let (false, None, Ball::Held(c)) = (in_possession, read, self.ball) {
                let a = &self.agents[c];
                if a.team != team && dist(self.pos(c), own) < 32.0 {
                    let ahead = KEEPER_READ() * (0.5 + 0.5 * self.anticipation(i));
                    play = ((a.x + a.vx * ahead).clamp(0.0, self.length()), (a.y + a.vy * ahead).clamp(0.0, self.width()));
                }
            }
            let ball_dist = dist(play, own).max(1.0);
            let stand_out = if read.is_some() {
                // Set for a header or a volley from there: near his line, a
                // step out for one from further away.
                (0.6 + 0.12 * ball_dist).clamp(1.0, 2.4)
            } else if in_possession {
                let sweep_out = if adv.keeper_in_build_up && ball_frac < 0.4 { 10.5 } else { 4.0 + 7.5 * ball_frac + 5.0 * b.sweep.max(0.0) };
                sweep_out.clamp(2.5, 16.5)
            } else {
                // Closer to line on crosses/long balls; step up to cut angle on medium-range central shots.
                let base_out = (1.4 + 3.0 * (1.0 - (ball_dist / 42.0).clamp(0.0, 1.0)) + 2.2 * b.sweep.max(0.0)).clamp(1.3, 5.2);
                // When ball is out near the touchline/corner, hold a balanced near-post/6-yard cross stance.
                if (play.1 - mid_y).abs() > 20.0 && ball_dist < 32.0 {
                    base_out.min(2.8)
                } else {
                    base_out
                }
            };
            let ux = (play.0 - own.0) / ball_dist;
            let uy = (play.1 - own.1) / ball_dist;
            let gx = (own.0 + dir_x * (ux * dir_x * stand_out).max(1.2)).clamp(1.2, self.length() - 1.2);
            let max_lat = if ball_dist < 18.0 { 3.15 } else { 2.5 };
            let gy = mid_y + (uy * stand_out * 1.15).clamp(-max_lat, max_lat);
            return (gx, gy);
        } else {
            // Defenders stay goal-side of the ball when defending; an outlet
            // stays up for the counter.
            if !in_possession && !b.outlet {
                let back = matches!(pos, CB | LB | RB);
                let midfield = self.in_midfield(i, slot.x, ball_frac);
                // The back line keeps a few yards between itself and the
                // ball, so that a runner has to go past somebody. (The
                // midfield gets goal-side of it in its own half: see below.)
                let cushion = if back { -0.045 } else { 0.03 };
                // The centre-forwards are the top of the block: with the ball
                // deep in their own half they hold around the edge of it,
                // to cut off the ball back and to break, rather than run
                // back into their own box.
                let floor = if pos == ST { self.forward_hold(i) } else { 0.0 };
                fx = fx.min((ball_frac + cushion).max(floor)).max(0.04);
                // Around the box the back line holds its line instead of
                // backing off onto its own goal line, and the midfield keeps
                // a few yards in front of it.
                let hold = self.hold_line(ball_frac);
                if back {
                    fx = fx.max(hold).min((ball_frac - 0.045).max(0.04));
                } else if midfield {
                    fx = fx.max(hold + LINE_GAP_MIN() / self.length());
                }
            }
            fx = fx.clamp(0.04, 0.96);
        }
        // A side not yet drilled out of possession holds its shape loosely.
        let drill = self.sheets[team].drill.out_of_possession;
        if !in_possession && drill < 1.0 && slot.position != GK {
            fx += 0.03 * (1.0 - drill) * (self.clock * 0.3 + i as f32).sin();
            fy += 0.04 * (1.0 - drill) * (self.clock * 0.23 + i as f32 * 1.3).cos();
        }
        // A player with little teamwork drifts from the shape on his own.
        if !in_possession && slot.position != GK {
            let drift = crate::pds::tuning::live::TEAMWORK_DRIFT();
            let tw = self.attr(i, |a| a.teamwork);
            if tw < drift {
                let loose = (drift - tw) / drift;
                fx += 0.025 * loose * (self.clock * 0.27 + i as f32 * 0.7).sin();
                fy += 0.03 * loose * (self.clock * 0.19 + i as f32 * 1.1).cos();
            }
        }
        let mut target = (self.to_x(team, fx), self.y_for(team, fy.clamp(0.02, 0.98)));
        // In its own half the midfield gets goal-side of the ball: nearer
        // the goal than the ball is, tucking in when the ball is central
        // and dropping off when it is wide.
        if !in_possession && !b.outlet && slot.position != GK && self.in_midfield(i, slot.x, ball_frac) {
            target = self.goal_side(team, target);
        }

        // Cover a teammate: stand between them and goal, a little off.
        if !in_possession && slot.position != GK {
            if let Some(k) = b.protect {
                if let Some(m) = self.on_pitch(team).into_iter().find(|&j| j != i && self.agents[j].k == usize::from(k)) {
                    let mp = self.pos(m);
                    let own = self.goal_centre(1 - team);
                    let d = dist(mp, own).max(0.1);
                    let cover = (mp.0 + (own.0 - mp.0) / d * 5.0, mp.1 + (own.1 - mp.1) / d * 5.0);
                    target = (target.0 + (cover.0 - target.0) * 0.35, target.1 + (cover.1 - target.1) * 0.35);
                }
            }
        }

        target
    }

    fn drain_energy(&mut self) {
        if self.step.is_multiple_of(60 * HZ) {
            // Shouts wear off over about a quarter of an hour.
            for t in 0..2 {
                for v in [&mut self.mood[t], &mut self.fire[t], &mut self.focus[t]] {
                    if *v != 0.0 {
                        *v *= SHOUT_FADE();
                        if v.abs() < 0.02 {
                            *v = 0.0;
                        }
                    }
                }
            }
            for a in &mut self.agents {
                if a.mood != 0.0 {
                    a.mood *= SHOUT_FADE();
                    if a.mood.abs() < 0.02 {
                        a.mood = 0.0;
                    }
                }
            }
            self.pds_minute();
        }
        let heat = if self.cond.weather == Weather::Hot { HEAT_DRAIN() } else { 1.0 } * (1.0 + PITCH_DRAIN() * self.pitch_gap().max(0.0));
        let dead = self.ball == Ball::Dead;
        let sprint_thr = energy::SPRINT_SPEED();
        for i in 0..self.agents.len() {
            if !self.agents[i].on_pitch {
                continue;
            }
            let team = self.agents[i].team;
            let effort = self.effort_mode(i);
            let fire = self.fire[team];
            let stamina = (f32::from(self.agents[i].eff.stamina) / 100.0).min(1.3);
            let nf = Self::natural_fitness(&self.agents[i]);
            let pressing = f32::from(self.instr(team).pressing) / 100.0;
            let spd = (self.agents[i].vx * self.agents[i].vx + self.agents[i].vy * self.agents[i].vy).sqrt();
            let is_gk = self.agents[i].slot.position == GK;
            let want_burst = self.agents[i].want_burst;

            // --- Short-burst Energy meter (drains on sprints, refills in lulls) ---
            let cap = energy_cap(self.agents[i].fitness);
            let sprinting = !dead && (spd > sprint_thr || (want_burst && spd > sprint_thr * 0.78));
            if sprinting {
                let intensity = if spd > sprint_thr {
                    (0.35 + (spd - sprint_thr) / 3.2).clamp(0.35, 1.35)
                } else {
                    0.65
                };
                let stam_mult = (energy::STAMINA_DRAIN_BASE() - energy::STAMINA_DRAIN_CUT() * stamina).clamp(0.4, 1.8);
                let burst_pos = if is_gk { 0.45 } else { 1.0 };
                let drain = energy::DRAIN_SPRINT() * intensity * stam_mult * heat * burst_pos * DT;
                let a = &mut self.agents[i];
                if a.burst >= drain {
                    a.burst -= drain;
                    a.overdrafting = false;
                } else {
                    a.burst = 0.0;
                    let allow_od = energy::OVERDRAFT() > 0.0
                        && effort >= 0
                        && a.fitness > MIN_ENERGY() + 0.01
                        && (effort > 0 || want_burst || fire > 0.25);
                    a.overdrafting = allow_od;
                }
                let cd = (energy::REFILL_DELAY() * (1.3 - 0.6 * nf)).clamp(0.0, 6.0);
                a.burst_cd = a.burst_cd.max(cd);
            } else {
                let a = &mut self.agents[i];
                a.overdrafting = false;
                a.burst_cd = (a.burst_cd - DT).max(0.0);
                if a.burst_cd <= 0.0 && a.burst < cap {
                    let mut rest = if dead {
                        1.35
                    } else if spd <= 1.8 {
                        1.0
                    } else {
                        (1.0 - (spd - 1.8) / (sprint_thr - 1.8).max(0.5)).clamp(0.0, 1.0)
                    };
                    if effort < 0 {
                        rest *= 1.15;
                    }
                    let nf_mult = (energy::NF_REFILL_BASE() + energy::NF_REFILL_GAIN() * nf).max(0.1);
                    let env = 1.0 / heat.max(1.0);
                    a.burst = (a.burst + energy::REFILL_RATE() * rest * nf_mult * env * DT).min(cap);
                }
            }

            // --- 90-minute match fitness: it follows the work done ---
            // Being out there costs a little, every metre run costs more, and
            // running fast costs far more again, so a side that runs and
            // presses harder tires sooner, and one that saves its legs keeps
            // them. A keeper's lighter load comes from his lighter running.
            let fast = (spd - DRAIN_FAST_FROM()).max(0.0);
            let od_mult = if self.agents[i].overdrafting && energy::OVERDRAFT() > 0.0 {
                1.0 + energy::OVERDRAFT() * (energy::OVERDRAFT_FITNESS_MULT() - 1.0)
            } else {
                1.0
            };
            let per_minute = work_drain(is_gk, pressing, spd * 0.06, fast * fast, stamina, heat) * od_mult;
            self.agents[i].fitness = (self.agents[i].fitness - per_minute * DT / 60.0).max(MIN_ENERGY());
            let new_cap = energy_cap(self.agents[i].fitness);
            if self.agents[i].burst > new_cap {
                self.agents[i].burst = new_cap;
            }
            if self.step.is_multiple_of(10 * HZ) {
                self.maybe_injure(i, INJURY_CHANCE());
            }
        }
    }

    // ----- analysis and match plans ---------------------------------------------

    /// Where every player stands, every two seconds, for heatmaps and
    /// average positions.
    fn sample_positions(&mut self) {
        let owner = match self.ball {
            Ball::Held(c) => Some(self.agents[c].team),
            _ => None,
        };
        for i in 0..self.agents.len() {
            if !self.agents[i].on_pitch {
                continue;
            }
            let team = self.agents[i].team;
            let raw = self.pos(i);
            let (x, y) = self.frame(team, raw);
            let cell = analysis::cell(x, y);
            let id = self.agents[i].player.id;
            let with_ball = owner == Some(team);
            // The team map leaves the keeper out: he would swamp it.
            if self.agents[i].slot.position != GK {
                let ta = &mut self.an.teams[team];
                ta.heat[cell] += 1;
                if owner.is_some() {
                    if with_ball {
                        ta.heat_in[cell] += 1;
                    } else {
                        ta.heat_out[cell] += 1;
                    }
                }
            }
            let pa = self.an.player(id, team as u8);
            pa.heat[cell] += 1;
            if owner.is_some() {
                if with_ball {
                    pa.heat_in[cell] += 1;
                } else {
                    pa.heat_out[cell] += 1;
                }
            }
            // Distance and sprints between samples two seconds apart (a
            // jump of more than 25 m is a restart, not running).
            if let Some((lx, ly, was)) = pa.last {
                let d = ((raw.0 - lx).powi(2) + (raw.1 - ly).powi(2)).sqrt();
                let sprinting = d > 13.0 && d < 25.0;
                if d < 25.0 {
                    pa.distance += d;
                }
                if sprinting && !was {
                    pa.sprints += 1;
                }
                pa.last = Some((raw.0, raw.1, sprinting));
            } else {
                pa.last = Some((raw.0, raw.1, false));
            }
            match owner {
                Some(t) if t == team => {
                    pa.sums[0] += x;
                    pa.sums[1] += y;
                    pa.sums[2] += 1.0;
                }
                Some(_) => {
                    pa.sums[3] += x;
                    pa.sums[4] += y;
                    pa.sums[5] += 1.0;
                }
                None => {}
            }
        }
        self.record_ring_sample();
    }

    /// Captures a high-leverage on-ball decision and the top open teammate
    /// alternatives for grounded post-match film-room conversations.
    fn record_decision(&mut self, c: usize, kind: u8, target_idx: usize, foot: f32) {
        if self.an.decisions.len() >= 260 {
            return;
        }
        let team = self.agents[c].team;
        let actor_id = self.agents[c].player.id;
        let p = self.pos(c);
        let hx = self.agents[c].hx;
        let hy = self.agents[c].hy;
        let goal = self.goal_centre(team);
        let action = match kind {
            1 => DecisionAction::Shot,
            2 => DecisionAction::Cross,
            3 => DecisionAction::Pass,
            4 => DecisionAction::Dribble,
            5 => DecisionAction::Clear,
            _ => DecisionAction::Hold,
        };
        let target_id = if kind == 3 && target_idx < self.agents.len() && target_idx != c {
            Some(self.agents[target_idx].player.id)
        } else {
            None
        };
        let pressure = self.pressure(c, 3.0).clamp(0.0, 1.0);
        let shot_xg = if kind == 1 { self.chance_at(team, p, self.pressure(c, 2.0)) } else { 0.0 };

        let actor_frac = self.to_frac(team, p.0);
        let opps = self.on_pitch(1 - team);
        let mates = self.on_pitch(team);
        let mut options: Vec<OpenOption> = Vec::new();
        for &m in mates.iter() {
            if m == c || self.agents[m].slot.position == GK {
                continue;
            }
            let mate_id = self.agents[m].player.id;
            if target_id == Some(mate_id) {
                continue;
            }
            let mp = self.pos(m);
            let d = dist(p, mp);
            if !(4.5..=34.0).contains(&d) {
                continue;
            }
            // Option A: Only count final-third / penalty-box attacking options,
            // never deep midfield or backward recycle outlets.
            let m_frac = self.to_frac(team, mp.0);
            let d_mate_goal = dist(mp, goal);
            if m_frac < 0.67 && d_mate_goal >= 28.0 {
                continue;
            }
            // Allow genuine box cutbacks when carrier is deep in the attacking area,
            // otherwise require the teammate to be ahead of the ball.
            let min_prog = if actor_frac >= 0.80 && m_frac >= 0.76 {
                actor_frac - 0.06
            } else {
                actor_frac + 0.03
            };
            if m_frac < min_prog {
                continue;
            }
            let mut nearest_opp = 30.0f32;
            let mut lane_clear = true;
            for &o in opps.iter() {
                let op = self.pos(o);
                let od = dist(mp, op);
                if od < nearest_opp {
                    nearest_opp = od;
                }
                let (lane_d, t) = segment_distance(op, p, mp);
                if t > 0.08 && t < 0.92 && lane_d < 2.1 {
                    lane_clear = false;
                }
            }
            let lead = self.lead_point(m);
            let pass_prob = self.pass_success(c, m, lead).0.clamp(0.0, 1.0);
            let receiver_xg = if d_mate_goal < 28.0 {
                self.chance_at(team, mp, self.pressure(m, 2.0))
            } else {
                0.0
            };
            let facing_dot = ((hx * (mp.0 - p.0) + hy * (mp.1 - p.1)) / d.max(0.01)).clamp(-1.0, 1.0);
            let window_ms = (nearest_opp / 6.2 * 1000.0).clamp(250.0, 3000.0).round() as u16;
            let mate_frame = self.frame(team, mp);
            options.push(OpenOption {
                id: mate_id,
                dist: (d * 10.0).round() / 10.0,
                nearest_opp_dist: (nearest_opp * 10.0).round() / 10.0,
                lane_clear,
                pass_prob: (pass_prob * 100.0).round() / 100.0,
                receiver_xg: (receiver_xg * 1000.0).round() / 1000.0,
                window_ms,
                facing_dot: (facing_dot * 100.0).round() / 100.0,
                pos: ((mate_frame.0 * 100.0).round() / 100.0, (mate_frame.1 * 100.0).round() / 100.0),
            });
        }

        // Rank alternatives by goal threat, box depth, and capped openness (8m cap
        // prevents deep touchline grass from outscoring an open striker in the box).
        options.sort_by(|a, b| {
            let score = |o: &OpenOption| {
                o.receiver_xg * 3.8
                    + (o.pos.0 - 0.65).max(0.0) * 0.70
                    + (o.nearest_opp_dist.min(8.0) / 8.0) * 0.35
                    + if o.lane_clear { 0.25 } else { 0.0 }
                    + o.pass_prob * 0.20
            };
            score(b).total_cmp(&score(a))
        });
        options.truncate(3);

        // Keep every shot, and keep final-third passes/crosses/dribbles where a
        // genuinely dangerous, passable teammate was free in front of the carrier.
        let notable_option = options.iter().any(|o| {
            o.lane_clear
                && o.pass_prob >= 0.58
                && o.facing_dot >= -0.10
                && (o.receiver_xg >= 0.08 || (o.pos.0 >= 0.78 && o.nearest_opp_dist >= 3.8))
        });
        let keep = action == DecisionAction::Shot || notable_option;
        if !keep {
            return;
        }

        let actor_frame = self.frame(team, p);
        let minute = self.minute_now();
        let second = (self.period_clock.max(0.0) as u32 % 60) as u8;
        let frame = if self.record { self.step / FRAME_EVERY } else { 0 };
        let score_diff = (i16::from(self.goals[team]) - i16::from(self.goals[1 - team])).clamp(-12, 12) as i8;
        self.an.decisions.push(DecisionMoment {
            team: team as u8,
            minute,
            second,
            frame,
            actor_id,
            action,
            actor_pos: ((actor_frame.0 * 100.0).round() / 100.0, (actor_frame.1 * 100.0).round() / 100.0),
            pressure: (pressure * 100.0).round() / 100.0,
            stamina: (self.agents[c].fitness * 100.0).round() / 100.0,
            score_diff,
            weak_foot: foot < 0.82,
            xg: (shot_xg * 1000.0).round() / 1000.0,
            target_id,
            // Dribbles succeed unless the carrier is dispossessed on a tackle.
            succeeded: action == DecisionAction::Dribble,
            outcome_goal: false,
            open_teammates: options,
        });
    }

    /// Appends one 0.5 Hz quantized pitch snapshot into `self.an.ring` during active play.
    fn record_ring_sample(&mut self) {
        if matches!(self.ball, Ball::Dead) {
            return;
        }
        let len = self.cond.pitch_length.max(1.0);
        let wid = self.cond.pitch_width.max(1.0);
        let minute = self.minute_now();
        let second = (self.clock.max(0.0) as u32 % 60) as u8;
        let quant = |v: f32, max_v: f32| ((v / max_v).clamp(0.0, 1.0) * 200.0).round() as u8;

        let ring = self.an.ring.get_or_insert_with(|| FrameRing {
            pitch_length: len,
            pitch_width: wid,
            slot_ids: self.agents.iter().take(22).map(|a| a.player.id).collect(),
            subs: Vec::new(),
            samples: Vec::new(),
        });

        // Detect any slot substitutions automatically.
        for (slot, a) in self.agents.iter().take(22).enumerate() {
            if let Some(prev_id) = ring.player_at(slot, minute) {
                if prev_id != a.player.id {
                    ring.subs.push((minute, slot as u8, a.player.id));
                }
            }
        }

        let holder = match self.ball {
            Ball::Held(c) if c < 22 => c as u8,
            _ => 255,
        };
        let mut pos = Vec::with_capacity(44);
        for a in self.agents.iter().take(22) {
            if a.on_pitch {
                pos.push(quant(a.x, len));
                pos.push(quant(a.y, wid));
            } else {
                pos.push(255);
                pos.push(255);
            }
        }
        ring.samples.push(RingSample {
            minute,
            second,
            ball: [quant(self.bx, len), quant(self.by, wid)],
            holder,
            pos,
        });
    }

    /// Note for the commentary when a plan or the assistant changes something.
    fn tactical_note(&mut self, team: usize, text: String) {
        self.push_note(team, NoteKind::Tactical { text });
    }

    /// Plays the side in another formation: each player moves to the
    /// nearest spot of the new shape and keeps their role where it fits.
    fn switch_formation(&mut self, team: usize, formation: &str) -> bool {
        if !crate::tactics::FORMATIONS.contains(&formation) || self.sheets[team].formation == formation {
            return false;
        }
        let new = crate::tactics::map_shape(&self.sheets[team].slots, &crate::tactics::formation_slots(formation));
        for a in self.agents.iter_mut().filter(|a| a.team == team && a.on_pitch) {
            let Some(&slot) = new.get(a.k) else { continue };
            a.slot = slot;
            a.oop_slot = slot;
            a.plan = a.plan.valid_for_shape(slot.position, slot.position);
            a.behaviour = behaviour_for(&a.player, slot.position, slot.position, &a.plan);
        }
        let sheet = &mut self.sheets[team];
        sheet.formation = formation.to_string();
        sheet.slots = new;
        sheet.oop_slots = Vec::new();
        true
    }

    /// Plan B: switches a side to a saved tactic. Players keep their places;
    /// each takes the roles of the nearest spot in the saved shape.
    fn use_tactic(&mut self, team: usize, sw: &crate::tactics::TacticSwitch) {
        if !sw.formation.is_empty() {
            self.switch_formation(team, &sw.formation);
        }
        self.sheets[team].instructions = sw.instructions.clone();
        for a in self.agents.iter_mut().filter(|a| a.team == team) {
            let near = sw.slots.iter().enumerate().min_by(|(_, p), (_, q)| {
                let d = |s: &Slot| (s.x - a.slot.x).powi(2) + (s.y - a.slot.y).powi(2);
                d(p).total_cmp(&d(q))
            });
            if let Some(plan) = near.and_then(|(j, _)| sw.plans.get(j)) {
                a.plan = plan.valid_for_shape(a.slot.position, a.oop_slot.position);
                a.behaviour = behaviour_for(&a.player, a.slot.position, a.oop_slot.position, &a.plan);
            }
        }
    }

    /// Effective score difference for `team`, including first-leg aggregate
    /// in a two-legged knockout tie.
    fn effective_diff(&self, team: usize) -> i16 {
        let match_diff = i16::from(self.goals[team]) - i16::from(self.goals[1 - team]);
        if self.cond.knockout && self.cond.aggregate != [0, 0] {
            match_diff + i16::from(self.cond.aggregate[team]) - i16::from(self.cond.aggregate[1 - team])
        } else {
            match_diff
        }
    }

    /// Recomputes an AI side's instructions cleanly from its kick-off base
    /// across all currently active plan rules so reverting a rule never
    /// leaves stale mutations stacked from an earlier state.
    fn recompute_ai_plan_instructions(&mut self, team: usize, rules: &[crate::tactics::PlanRule]) {
        let mut ins = self.ai_base[team].clone().unwrap_or_else(|| self.start_instr[team].clone());
        for (k, rule) in rules.iter().enumerate() {
            if self.plan_active[team].get(k).copied().unwrap_or(false) {
                rule.then.preset.apply(&mut ins);
                if let Some(m) = rule.then.mentality {
                    ins.mentality = m.min(100);
                }
            }
        }
        self.sheets[team].instructions = ins;
    }

    /// Checks the match plans once a minute: rules whose conditions now
    /// hold make their change; rules that stop holding go back if told to;
    /// planned substitutions happen when due.
    fn run_plans(&mut self) {
        let minute = (self.clock / 60.0) as u16;
        for team in 0..2 {
            let plan = self.sheets[team].match_plan.clone();
            if plan.rules.is_empty() && plan.subs.is_empty() {
                continue;
            }
            let diff = self.effective_diff(team);
            let ours = self.on_pitch(team).len();
            let theirs = self.on_pitch(1 - team).len();
            let outfield: Vec<usize> = self.on_pitch(team).into_iter().filter(|&i| self.agents[i].slot.position != GK).collect();
            let energy = outfield.iter().map(|&i| self.agents[i].fitness).sum::<f32>() / outfield.len().max(1) as f32;
            let weather = format!("{:?}", self.cond.weather).to_lowercase();
            let opp_formation = self.sheets[1 - team].formation.clone();
            let ai_side = !self.manual[team];
            let mut ai_changed = false;
            for (k, rule) in plan.rules.iter().enumerate() {
                let w = &rule.when;
                let holds = minute >= u16::from(w.from_minute)
                    && (w.to_minute == 0 || minute < u16::from(w.to_minute))
                    && w.score.holds(diff)
                    && w.men.holds(ours, theirs)
                    && (w.tired_below == 0 || energy < f32::from(w.tired_below) / 100.0)
                    && (w.weather.is_empty() || w.weather.to_lowercase() == weather)
                    && (w.opponent_formation.is_empty() || w.opponent_formation == opp_formation);
                let active = self.plan_active[team].get(k).copied().unwrap_or(false);
                if holds && !active && !self.plan_fired[team].get(k).copied().unwrap_or(false) {
                    if rule.revert {
                        self.plan_saved[team][k] = Some((self.sheets[team].instructions.clone(), Some(self.sheets[team].formation.clone())));
                        if rule.then.switch.is_some() {
                            let roles = self.agents.iter().enumerate().filter(|(_, a)| a.team == team).map(|(j, a)| (j, a.plan.clone())).collect();
                            self.plan_roles[team][k] = Some(roles);
                        }
                    } else {
                        self.plan_fired[team][k] = true;
                    }
                    self.plan_active[team][k] = true;
                    if ai_side && self.ai_base[team].is_none() {
                        self.ai_base[team] = Some(self.start_instr[team].clone());
                    }
                    if let Some(sw) = &rule.then.switch {
                        self.use_tactic(team, sw);
                    }
                    if ai_side && rule.then.switch.is_none() {
                        ai_changed = true;
                    } else {
                        let ins = &mut self.sheets[team].instructions;
                        rule.then.preset.apply(ins);
                        if let Some(m) = rule.then.mentality {
                            ins.mentality = m.min(100);
                        }
                    }
                    if let Some(f) = &rule.then.formation {
                        self.switch_formation(team, f);
                    }
                    let name = if rule.name.is_empty() { rule.then.preset.label().to_string() } else { rule.name.clone() };
                    self.tactical_note(team, format!("Match plan: {name}."));
                } else if !holds && active {
                    self.plan_active[team][k] = false;
                    if let Some((ins, formation)) = self.plan_saved[team][k].take() {
                        if ai_side && rule.then.switch.is_none() {
                            ai_changed = true;
                        } else {
                            self.sheets[team].instructions = ins;
                        }
                        if let Some(f) = formation {
                            if self.ai_plan_b_mode[team] == 0 {
                                self.switch_formation(team, &f);
                            }
                        }
                        if let Some(roles) = self.plan_roles[team][k].take() {
                            for (j, plan) in roles {
                                let a = &mut self.agents[j];
                                a.plan = plan.valid_for_shape(a.slot.position, a.oop_slot.position);
                                a.behaviour = behaviour_for(&a.player, a.slot.position, a.oop_slot.position, &a.plan);
                            }
                        }
                        let name = if rule.name.is_empty() { rule.then.preset.label().to_string() } else { rule.name.clone() };
                        self.tactical_note(team, format!("Match plan: back to the usual approach ({name} no longer applies)."));
                    }
                }
            }
            if ai_changed {
                self.recompute_ai_plan_instructions(team, &plan.rules);
                self.plan_now = true;
            }
            for (k, sub) in plan.subs.iter().enumerate() {
                if self.plan_subs_done[team].get(k).copied().unwrap_or(true) || minute < u16::from(sub.minute) || !sub.score.holds(diff) {
                    continue;
                }
                self.plan_subs_done[team][k] = true;
                let (Some(off), Some(on)) = (sub.off, sub.on) else { continue };
                if self.subs_used[team] >= MAX_SUBS() {
                    continue;
                }
                let used = self.agents.iter().any(|a| a.team == team && a.player.id == on);
                let i = self.agents.iter().position(|a| a.team == team && a.on_pitch && a.player.id == off);
                let new = self.sheets[team].bench.iter().find(|p| p.id == on).cloned();
                if let (false, Some(i), Some(new)) = (used, i, new) {
                    let text = format!("Planned change: {} replaces {}.", new.name, self.agents[i].player.name);
                    self.bring_on(i, new);
                    self.tactical_note(team, text);
                }
            }
        }
    }

    /// What the assistant would suggest to a side right now, gated by the
    /// assistant manager's tactical reading skill.
    pub(crate) fn suggestions(&self, team: usize) -> Vec<Suggestion> {
        let mut out = Vec::new();
        let skill = self.sheets[team].ai.tactical_skill();
        let minute = self.clock / 60.0;
        let diff = i16::from(self.goals[team]) - i16::from(self.goals[1 - team]);
        let ins = self.instr(team);
        let (ours, theirs) = (self.on_pitch(team).len(), self.on_pitch(1 - team).len());
        let say = |out: &mut Vec<Suggestion>, text: String, preset: PlanPreset, player: Option<Id>| out.push(Suggestion { text, preset, player });
        if ours < theirs {
            say(&mut out, "We are a man down: tighten up and keep the shape.".into(), PlanPreset::TenMen, None);
        } else if ours > theirs && diff <= 0 {
            say(&mut out, "They are a man down: stretch them and move the ball quickly side to side.".into(), PlanPreset::OpponentTenMen, None);
        }
        if minute >= 60.0 && diff < 0 && ins.mentality < 65 {
            say(&mut out, "We are behind and running out of time: commit more players forward.".into(), PlanPreset::ChaseGoal, None);
        }
        if minute >= 75.0 && diff > 0 && ins.mentality > 40 {
            say(&mut out, "We are ahead late on: protect the lead.".into(), PlanPreset::ProtectLead, None);
        }
        if skill >= 50 {
            let (st, ot) = (&self.stats[team], &self.stats[1 - team]);
            if ot.shots >= 6 && ot.xg > 2.0 * st.xg.max(0.2) {
                say(&mut out, "They are getting too many chances: sit deeper and play on the break.".into(), PlanPreset::SitDeep, None);
            }
            let total = self.possession_time.iter().sum::<f32>().max(1.0);
            if minute > 20.0 && self.possession_time[team] / total < 0.36 && ins.tempo > 55 {
                say(&mut out, "We keep giving the ball away: slow it down and keep it.".into(), PlanPreset::KeepBall, None);
            }
        }
        if skill >= 60 && self.an.teams[1 - team].crosses >= 12 && ins.cross_engagement != CrossEngagement::Stop {
            say(&mut out, "Their crosses keep coming in: tell the wide players to stop them.".into(), PlanPreset::None, None);
        }
        let mut tired: Vec<usize> = self.on_pitch(team).into_iter().filter(|&i| self.agents[i].fitness < 0.45 && self.agents[i].slot.position != GK).collect();
        tired.sort_by(|&a, &b| self.agents[a].fitness.total_cmp(&self.agents[b].fitness));
        if let Some(&i) = tired.first() {
            let p = &self.agents[i].player;
            say(&mut out, format!("{} is out on their feet: consider a change.", p.name), PlanPreset::None, Some(p.id));
        } else if skill >= 60 {
            if let Some(i) = self.on_pitch(team).into_iter().find(|&i| self.agents[i].overdrafting && self.agents[i].fitness < 0.6 && self.agents[i].slot.position != GK) {
                let p = &self.agents[i].player;
                say(&mut out, format!("{} is redlining on empty energy: ease his effort or bring him off.", p.name), PlanPreset::None, Some(p.id));
            }
        }
        if skill >= 50 {
            if let Some(i) = self
                .on_pitch(team)
                .into_iter()
                .find(|&i| self.agents[i].yellow == 1 && self.attr(i, |a| a.aggression) > 0.65 && self.agents[i].plan.instructions.tackling >= 0)
            {
                let p = &self.agents[i].player;
                say(&mut out, format!("{} is on a booking and loves a tackle: tell them to stay on their feet.", p.name), PlanPreset::None, Some(p.id));
            }
        }
        let cap = if skill < 45 {
            2
        } else if skill < 65 {
            3
        } else {
            4
        };
        out.truncate(cap);
        out
    }

    // ----- substitutions ----------------------------------------------------------

    /// AI managers read the match every minute, as a manager on the
    /// touchline does: the score, the clock, a red card either way, and how
    /// tired the side is. They chase a game they are losing (harder the
    /// later it gets), protect a narrow lead, ease off with a big one, drop
    /// deeper with ten men and push on against ten. Every change is made
    /// from the side's own starting instructions, so it can be undone when
    /// the score changes again.
    fn ai_tactics(&mut self) {
        let minute = self.clock / 60.0;
        for team in 0..2 {
            if self.manual[team] {
                continue;
            }
            if !self.sheets[team].match_plan.rules.is_empty() {
                self.ai_live_read(team, minute);
                continue;
            }
            let diff = self.effective_diff(team);
            let men = self.on_pitch(team).len() as i8 - self.on_pitch(1 - team).len() as i8;
            let stance = match diff {
                d if d <= -2 && minute >= 65.0 => AiStance::AllOut,
                -1 if minute >= 75.0 => AiStance::AllOut,
                d if d <= -2 && minute >= 30.0 => AiStance::Chase,
                -1 if minute >= 55.0 => AiStance::Chase,
                0 if minute >= 78.0 && (team == 0 && self.cond.home_advantage || self.sheets[team].ai.stakes > 0) => AiStance::Push,
                1 if minute >= 84.0 => AiStance::SeeOut,
                1 if minute >= 70.0 => AiStance::Hold,
                d if d >= 2 && minute >= 60.0 => AiStance::Cruise,
                _ => AiStance::Start,
            };
            let outfield: Vec<usize> = self.on_pitch(team).into_iter().filter(|&i| self.agents[i].slot.position != GK).collect();
            let legs = outfield.iter().map(|&i| self.agents[i].fitness).sum::<f32>() / outfield.len().max(1) as f32;
            let tired = legs < AI_TIRED_LEGS();
            let now = (stance, men.signum(), tired);
            if self.ai_stance[team] != now {
                let first = self.ai_stance[team].0 == AiStance::Start && self.ai_stance[team].1 == 0 && !self.ai_stance[team].2;
                let before = self.ai_stance[team];
                self.ai_stance[team] = now;
                if self.ai_base[team].is_none() {
                    self.ai_base[team] = Some(self.sheets[team].instructions.clone());
                }
                let base = self.ai_base[team].clone().expect("just set");
                let mut ins = base.clone();
                let up = |v: u8, d: i16| (i16::from(v) + d).clamp(0, 100) as u8;
                match stance {
                    AiStance::Start => {}
                    AiStance::Chase => {
                        ins.mentality = up(base.mentality, 10).max(62);
                        ins.pressing = up(base.pressing, 10);
                        ins.engagement = up(base.engagement, 10);
                    }
                    AiStance::AllOut => {
                        ins.mentality = up(base.mentality, 25).max(82);
                        ins.directness = up(base.directness, 15);
                        ins.tempo = up(base.tempo, 10);
                        ins.shots = Amount::More;
                        ins.pressing = up(base.pressing, 15);
                        ins.engagement = up(base.engagement, 15);
                    }
                    AiStance::Push => ins.mentality = up(base.mentality, 8),
                    AiStance::Hold => {
                        ins.mentality = up(base.mentality, -8).min(42);
                        ins.engagement = up(base.engagement, -10);
                    }
                    AiStance::SeeOut => {
                        ins.mentality = up(base.mentality, -15).min(30);
                        ins.engagement = up(base.engagement, -15);
                        ins.tempo = up(base.tempo, -15);
                        ins.time_wasting = true;
                    }
                    AiStance::Cruise => {
                        ins.mentality = base.mentality.min(45);
                        ins.time_wasting = minute >= 80.0;
                    }
                }
                if men < 0 && stance != AiStance::AllOut {
                    ins.mentality = up(ins.mentality, -10);
                    ins.pressing = up(ins.pressing, -15);
                    ins.engagement = up(ins.engagement, -10);
                    ins.line_height = up(ins.line_height, -10);
                } else if men > 0 && stance != AiStance::SeeOut {
                    ins.mentality = up(ins.mentality, 8);
                    ins.pressing = up(ins.pressing, 5);
                }
                ins.advanced.energy_effort = match stance {
                    AiStance::AllOut => Amount::More,
                    AiStance::Chase if minute >= 70.0 => Amount::More,
                    AiStance::Cruise => Amount::Less,
                    _ if tired => Amount::Less,
                    _ => base.advanced.energy_effort,
                };
                self.sheets[team].instructions = ins;
                self.plan_now = true;
                if !(first && stance == AiStance::Start) {
                    let name = self.sheets[team].short_name.clone();
                    let text = if men.signum() != before.1 && men < 0 {
                        Some(format!("{name} reorganise after the red card and sit deeper."))
                    } else if men.signum() != before.1 && men > 0 {
                        Some(format!("{name} push on against ten men."))
                    } else if stance == before.0 && tired != before.2 {
                        if !tired || self.sheets[team].instructions.advanced.energy_effort != Amount::Less {
                            None
                        } else {
                            Some(format!("{name} are tiring and start to save their legs."))
                        }
                    } else {
                        match stance {
                            AiStance::Chase => Some(format!("{name} push more men forward in search of a goal.")),
                            AiStance::AllOut => Some(format!("{name} throw everything forward.")),
                            AiStance::Push => Some(format!("{name} go for the win.")),
                            AiStance::Hold => Some(format!("{name} drop deeper to protect the lead.")),
                            AiStance::SeeOut => Some(format!("{name} try to see the game out.")),
                            AiStance::Cruise => Some(format!("{name} take their foot off the gas.")),
                            AiStance::Start if before.0 != AiStance::Start => Some(format!("{name} go back to their starting plan.")),
                            AiStance::Start => None,
                        }
                    };
                    if let Some(t) = text {
                        self.tactical_note(team, t);
                    }
                }
            }
            self.ai_live_read(team, minute);
        }
    }

    /// Live diagnostic reading by an AI manager: reacts to xG dominance,
    /// cross barrages, booked aggressive players, hot opposing creators,
    /// tired legs, match stakes, and late Plan B formation switches based on
    /// the manager's tactical knowledge and flexibility.
    fn ai_live_read(&mut self, team: usize, minute: f32) {
        let ai = self.sheets[team].ai;
        let skill = ai.tactical_skill();
        let flex = ai.flex_level();
        let diff = self.effective_diff(team);
        let opp = 1 - team;
        let name = self.sheets[team].short_name.clone();

        // Tired-legs conservation when not chasing late.
        if minute >= 60.0 && diff >= 0 {
            let outfield: Vec<usize> = self.on_pitch(team).into_iter().filter(|&i| self.agents[i].slot.position != GK).collect();
            let legs = outfield.iter().map(|&i| self.agents[i].fitness).sum::<f32>() / outfield.len().max(1) as f32;
            if legs < AI_TIRED_LEGS() && self.sheets[team].instructions.advanced.energy_effort != Amount::Less {
                self.sheets[team].instructions.advanced.energy_effort = Amount::Less;
                self.plan_now = true;
            }
        }

        // Periodic tactical reading every 12 minutes from 22' onward.
        if minute < 22.0 || self.clock - self.ai_last_read[team] < 12.0 * 60.0 {
            return;
        }
        self.ai_last_read[team] = self.clock;
        if skill < 45 {
            return;
        }
        if self.ai_base[team].is_none() {
            self.ai_base[team] = Some(self.start_instr[team].clone());
        }

        // 1. Protect booked aggressive players (skill >= 50).
        if skill >= 50 {
            let booked_hothead = self.on_pitch(team).into_iter().find(|&i| {
                self.agents[i].yellow == 1 && self.attr(i, |a| a.aggression) > 0.65 && self.agents[i].plan.instructions.tackling >= 0
            });
            if let Some(i) = booked_hothead {
                self.agents[i].plan.instructions.tackling = -1;
                let (pos, oop) = (self.agents[i].slot.position, self.agents[i].oop_slot.position);
                self.agents[i].behaviour = behaviour_for(&self.agents[i].player, pos, oop, &self.agents[i].plan);
                let pname = self.agents[i].player.name.clone();
                self.tactical_note(team, format!("{name} tell booked {pname} to stay on his feet."));
            }
        }

        // 2. Stop cross barrage (skill >= 45).
        if self.an.teams[opp].crosses >= 10 && self.sheets[team].instructions.cross_engagement != CrossEngagement::Stop {
            self.sheets[team].instructions.cross_engagement = CrossEngagement::Stop;
            if let Some(b) = self.ai_base[team].as_mut() {
                b.cross_engagement = CrossEngagement::Stop;
            }
            self.plan_now = true;
            self.tactical_note(team, format!("{name} instruct their wide players to shut down the crosses."));
            return;
        }

        // 3. Conceding heavy xG without being behind: tighten up & counter (skill >= 50).
        let (st, ot) = (&self.stats[team], &self.stats[opp]);
        if skill >= 50 && diff >= 0 && ot.shots >= 6 && ot.xg > 1.8 * st.xg.max(0.25) {
            let ins = &mut self.sheets[team].instructions;
            if ins.line_height > 32 || ins.engagement > 35 {
                ins.line_height = ins.line_height.saturating_sub(8).max(25);
                ins.engagement = ins.engagement.saturating_sub(8).max(25);
                ins.on_win = crate::tactics::OnWin::Counter;
                if let Some(b) = self.ai_base[team].as_mut() {
                    b.line_height = b.line_height.saturating_sub(8).max(25);
                    b.engagement = b.engagement.saturating_sub(8).max(25);
                    b.on_win = crate::tactics::OnWin::Counter;
                }
                self.plan_now = true;
                self.tactical_note(team, format!("{name} drop their block to stem the tide of chances."));
                return;
            }
        }

        // 4. Close down / tight-mark a rampant opposing playmaker or attacker (skill >= 60).
        if skill >= 60 {
            let goals = self.goals;
            let danger = self
                .on_pitch(opp)
                .into_iter()
                .filter(|&i| !matches!(self.agents[i].slot.position, GK | CB | LB | RB))
                .map(|i| (i, match_rating(&self.agents[i], goals)))
                .filter(|&(i, r)| r >= 7.6 && Some(self.agents[i].player.id) != self.ai_marked[team])
                .max_by(|a, b| a.1.total_cmp(&b.1));
            if let Some((di, _)) = danger {
                let target_id = self.agents[di].player.id;
                let target_name = self.agents[di].player.name.clone();
                let marker = self
                    .on_pitch(team)
                    .into_iter()
                    .filter(|&i| matches!(self.agents[i].slot.position, DM | CM | CB) && self.agents[i].plan.instructions.mark_player.is_none())
                    .max_by(|&a, &b| self.attr(a, |x| x.marking).total_cmp(&self.attr(b, |x| x.marking)));
                if let Some(mi) = marker {
                    self.agents[mi].plan.instructions.mark_player = Some(target_id);
                    self.agents[mi].plan.instructions.pressing = 1;
                    let (pos, oop) = (self.agents[mi].slot.position, self.agents[mi].oop_slot.position);
                    self.agents[mi].behaviour = behaviour_for(&self.agents[mi].player, pos, oop, &self.agents[mi].plan);
                    self.ai_marked[team] = Some(target_id);
                    let mname = self.agents[mi].player.name.clone();
                    self.tactical_note(team, format!("{name} assign {mname} to shadow {target_name} closely."));
                    return;
                }
            }
        }

        // 5. Plan B mid-match formation shift (skill >= 55 & flexible),
        //    allowing reversal if the scoreline flips late on.
        if skill >= 55 && flex >= 0.55 {
            let cur = self.sheets[team].formation.clone();
            let chasing = (minute >= 68.0 && diff < 0) || (minute >= 78.0 && diff == 0 && ai.stakes > 0);
            let shutting_up = (minute >= 78.0 && diff == 1) || (minute >= 80.0 && diff == 0 && ai.stakes < 0);
            if chasing && self.ai_plan_b_mode[team] != 1 {
                let target = if cur.starts_with('3') || cur.starts_with('5') { "3-4-3" } else { "4-2-4" };
                if cur != target && self.switch_formation(team, target) {
                    self.ai_plan_b_mode[team] = 1;
                    self.tactical_note(team, format!("{name} switch to a {target} to chase a goal."));
                }
            } else if shutting_up && self.ai_plan_b_mode[team] != -1 && !cur.starts_with('5') {
                let target = "5-4-1";
                if self.switch_formation(team, target) {
                    self.ai_plan_b_mode[team] = -1;
                    self.tactical_note(team, format!("{name} shift into a {target} to lock down the result."));
                }
            }
        }
    }

    /// An AI side that loses a defender to a red card fills the hole: a
    /// forward makes way for a defender from the bench while there are
    /// changes left, otherwise the deepest midfielder drops in.
    fn ai_after_red(&mut self, team: usize, gone: usize) {
        let (slot, oop) = (self.agents[gone].slot, self.agents[gone].oop_slot);
        if !matches!(slot.position, CB | LB | RB) {
            return;
        }
        let name = self.sheets[team].short_name.clone();
        let on = self.on_pitch(team);
        if self.subs_used[team] < MAX_SUBS() && self.clock < 82.0 * 60.0 {
            let used: Vec<Id> = self.agents.iter().filter(|a| a.team == team).map(|a| a.player.id).collect();
            let defender = self.sheets[team]
                .bench
                .iter()
                .filter(|p| !used.contains(&p.id) && matches!(p.natural_position, CB | LB | RB))
                .max_by(|a, b| sub_fit(a, slot.position).total_cmp(&sub_fit(b, slot.position)))
                .cloned();
            let forward = on
                .iter()
                .copied()
                .filter(|&i| matches!(self.agents[i].slot.position, ST | LW | RW | AM))
                .min_by(|&a, &b| self.agents[a].fitness.total_cmp(&self.agents[b].fitness).then(a.cmp(&b)));
            if let (Some(new), Some(f)) = (defender, forward) {
                let off = self.agents[f].player.name.clone();
                let on_name = new.name.clone();
                self.bring_on(f, new);
                let a = &mut self.agents[f];
                a.slot = slot;
                a.oop_slot = oop;
                a.plan = SlotPlan::default_for(slot.position);
                a.behaviour = behaviour_for(&a.player, slot.position, oop.position, &a.plan);
                self.plan_now = true;
                self.tactical_note(team, format!("{name} sacrifice {off} for {on_name} to shore up the defence."));
                return;
            }
        }
        let mid = on
            .iter()
            .copied()
            .filter(|&i| matches!(self.agents[i].slot.position, DM | CM))
            .min_by(|&a, &b| self.agents[a].slot.x.total_cmp(&self.agents[b].slot.x).then(a.cmp(&b)));
        if let Some(m) = mid {
            let a = &mut self.agents[m];
            a.slot = slot;
            a.oop_slot = oop;
            a.plan = SlotPlan::default_for(slot.position);
            a.behaviour = behaviour_for(&a.player, slot.position, oop.position, &a.plan);
            let who = a.player.name.clone();
            self.plan_now = true;
            self.tactical_note(team, format!("{who} drops into the back line for {name}."));
        }
    }

    /// An AI side holding a narrow lead late on swaps a tiring forward for
    /// a defensive midfielder, who sits in front of the back line.
    fn defensive_change(&mut self, team: usize) -> bool {
        let used: Vec<Id> = self.agents.iter().filter(|a| a.team == team).map(|a| a.player.id).collect();
        let holder = self.sheets[team]
            .bench
            .iter()
            .filter(|p| !used.contains(&p.id) && matches!(p.natural_position, DM | CB | CM))
            .max_by(|a, b| sub_fit(a, DM).total_cmp(&sub_fit(b, DM)))
            .cloned();
        let Some(new) = holder else { return false };
        let off = self
            .on_pitch(team)
            .into_iter()
            .filter(|&i| matches!(self.agents[i].slot.position, ST | LW | RW | AM))
            .min_by(|&a, &b| self.agents[a].fitness.total_cmp(&self.agents[b].fitness).then(a.cmp(&b)));
        let Some(i) = off else { return false };
        let (off_name, on_name) = (self.agents[i].player.name.clone(), new.name.clone());
        self.bring_on(i, new);
        let slot = self.agents[i].slot;
        let y = 0.5 + (slot.y - 0.5) * 0.4;
        let a = &mut self.agents[i];
        a.slot = Slot { position: DM, x: 0.3, y };
        a.oop_slot = Slot { position: DM, x: 0.26, y };
        a.plan = SlotPlan::default_for(DM);
        a.behaviour = behaviour_for(&a.player, DM, DM, &a.plan);
        self.plan_now = true;
        let name = self.sheets[team].short_name.clone();
        self.tactical_note(team, format!("{name} bring on {on_name} for {off_name} to protect the lead."));
        true
    }

    fn substitutions(&mut self) {
        // The minute on the scoreboard.
        let minute = f32::from(self.minute().0);
        for team in 0..2 {
            if self.manual[team] {
                self.bench_subs(team);
                continue;
            }
            self.ai_warm_ups(team, minute);
            if minute < 55.0 {
                continue;
            }
            if self.subs_used[team] >= MAX_SUBS() {
                continue;
            }
            // Behind after 65 minutes: a defender or holding player off for a forward.
            let diff = self.effective_diff(team);
            if minute > 65.0 && diff < 0 && !self.ai_sub_done[team] && self.attacking_change(team) {
                self.ai_sub_done[team] = true;
                continue;
            }
            // A goal up late on: a forward off for a holding player.
            if minute > 80.0 && diff == 1 && !self.ai_def_sub_done[team] && self.defensive_change(team) {
                self.ai_def_sub_done[team] = true;
                continue;
            }
            // Fresh legs, when they are worth more than a tired player: the
            // three who have faded most are weighed against the best man on
            // the bench for their place. The changes come a few minutes apart,
            // and the last one is kept back for an injury until late on.
            if self.clock - self.ai_tired_sub_at[team] < AI_SUB_GAP() * 60.0 {
                continue;
            }
            if self.subs_used[team] + 1 >= MAX_SUBS() && minute < touchline::KEEP_ONE_UNTIL() {
                continue;
            }
            let mut tired: Vec<usize> = self.on_pitch(team).into_iter().filter(|&i| self.agents[i].slot.position != GK).collect();
            tired.sort_by(|&a, &b| self.agents[a].fitness.total_cmp(&self.agents[b].fitness).then(a.cmp(&b)));
            let used: Vec<Id> = self.agents.iter().filter(|a| a.team == team).map(|a| a.player.id).collect();
            let worth = |i: usize| {
                let a = &self.agents[i];
                let pos = a.slot.position;
                let ability = |p: &MatchPlayer| f32::from(crate::worldgen::ability_for(pos, &p.attributes)) - if p.natural_position == pos { 0.0 } else { 6.0 };
                let fresh = self.sheets[team]
                    .bench
                    .iter()
                    .filter(|p| !used.contains(&p.id) && p.natural_position != GK)
                    .max_by(|x, y| sub_fit(x, pos).total_cmp(&sub_fit(y, pos)));
                fresh.is_some_and(|p| fresh_legs_pay(ability(&a.player), a.fitness, ability(p), p.condition, minute))
            };
            if let Some(i) = tired.into_iter().take(3).find(|&i| worth(i)) {
                if self.substitute(i) {
                    self.ai_tired_sub_at[team] = self.clock;
                }
            }
        }
    }

    /// A computer manager gets substitutes ready as a human manager can:
    /// from early in the second half, the men he would bring on for his most
    /// tired players (and a forward when behind) warm up along the
    /// touchline, a few at a time, so they come on sharp.
    fn ai_warm_ups(&mut self, team: usize, minute: f32) {
        let left = MAX_SUBS().saturating_sub(self.subs_used[team]);
        if minute < AI_WARM_FROM() || left == 0 {
            return;
        }
        let warming = |s: &Self, id: Option<Id>| {
            s.bench_prep.iter().filter(|p| usize::from(p.team) == team && p.warm_from.is_some() && id.is_none_or(|id| p.id == id)).count()
        };
        let room = usize::from(AI_WARMING().min(left)).saturating_sub(warming(self, None));
        if room == 0 {
            return;
        }
        let used: Vec<Id> = self.agents.iter().filter(|a| a.team == team).map(|a| a.player.id).collect();
        let mut want: Vec<Id> = Vec::new();
        if self.effective_diff(team) < 0 {
            let forward = self.sheets[team]
                .bench
                .iter()
                .filter(|p| !used.contains(&p.id) && matches!(p.natural_position, ST | LW | RW | AM))
                .max_by(|a, b| sub_fit(a, a.natural_position).total_cmp(&sub_fit(b, b.natural_position)));
            want.extend(forward.map(|p| p.id));
        }
        let mut tired: Vec<usize> = self.on_pitch(team).into_iter().filter(|&i| self.agents[i].slot.position != GK).collect();
        tired.sort_by(|&a, &b| self.agents[a].fitness.total_cmp(&self.agents[b].fitness).then(a.cmp(&b)));
        for i in tired.into_iter().take(3) {
            let pos = self.agents[i].slot.position;
            let fresh = self.sheets[team]
                .bench
                .iter()
                .filter(|p| !used.contains(&p.id) && p.natural_position != GK && !want.contains(&p.id))
                .max_by(|x, y| sub_fit(x, pos).total_cmp(&sub_fit(y, pos)));
            want.extend(fresh.map(|p| p.id));
        }
        let clock = self.clock;
        let start: Vec<Id> = want.into_iter().filter(|&id| warming(self, Some(id)) == 0).take(room).collect();
        for id in start {
            self.prep_mut(team, id).warm_from = Some(clock);
        }
    }

    /// The bench's job for a side whose manager hands it the substitutions:
    /// tired players off within the manager's limits, and a forward on when
    /// chasing the game if the manager allows it. How well the bench reads
    /// tiredness depends on who does it.
    fn bench_subs(&mut self, team: usize) {
        let Some(t) = self.sheets[team].match_plan.touchline.clone().filter(|t| t.subs) else { return };
        // The minute on the scoreboard, as the player set it.
        let minute = f32::from(self.minute().0);
        if minute < f32::from(t.from_minute.min(120)) {
            return;
        }
        let cap = t.max_subs.min(MAX_SUBS());
        let held = u8::from(t.keep_one && minute < touchline::KEEP_ONE_UNTIL());
        if self.subs_used[team] + held >= cap {
            return;
        }
        // A weaker reader of the game misjudges who is tired.
        let blur = (100.0 - f32::from(t.skill.clamp(1, 100))) / 100.0 * touchline::MISREAD();
        let diff = self.effective_diff(team);
        if t.boldness > 0 && minute > touchline::BOLD_MINUTE() && diff < 0 && !self.ai_sub_done[team] {
            let before = self.subs_used[team];
            if self.attacking_change(team) && self.subs_used[team] > before {
                self.ai_sub_done[team] = true;
                let text = format!("{} sends on another forward to chase the game.", t.who);
                self.tactical_note(team, text);
                return;
            }
        }
        // Late on, the bench is quicker to bring on fresh legs.
        let threshold = f32::from(t.tired_below.min(100)) / 100.0 + if minute > 75.0 { 0.05 } else { 0.0 };
        let mut seen: Vec<(usize, f32)> = Vec::new();
        for i in self.on_pitch(team) {
            if self.agents[i].slot.position == GK || t.protect.contains(&self.agents[i].player.id) {
                continue;
            }
            let noise = if blur > 0.0 { (self.rng.f64() as f32 - 0.5) * 2.0 * blur } else { 0.0 };
            seen.push((i, self.agents[i].fitness + noise));
        }
        let Some((i, _)) = seen.into_iter().filter(|(_, e)| *e < threshold).min_by(|a, b| a.1.total_cmp(&b.1)) else { return };
        let off = self.agents[i].player.name.clone();
        if t.boldness < 0 {
            // Cautious: only a like-for-like change.
            let pos = self.agents[i].slot.position;
            let used: Vec<Id> = self.agents.iter().filter(|a| a.team == team).map(|a| a.player.id).collect();
            if !self.sheets[team].bench.iter().any(|p| !used.contains(&p.id) && p.natural_position == pos) {
                return;
            }
        }
        if self.substitute(i) {
            let on = self.agents[i].player.name.clone();
            let text = format!("{}: {on} on for {off}, who was tiring.", t.who);
            self.tactical_note(team, text);
        }
    }

    /// Whether the bench replaces an injured player at once for this side.
    fn bench_treats_injuries(&self, team: usize) -> bool {
        self.sheets[team].match_plan.touchline.as_ref().is_some_and(|t| t.subs && self.subs_used[team] < t.max_subs.min(MAX_SUBS()))
    }

    /// Shouts from the bench by the score, the clock and the mood on the pitch.
    fn bench_shouts(&mut self) {
        // The minute on the scoreboard, as the player set it.
        let minute = f32::from(self.minute().0);
        for team in 0..2 {
            if !self.manual[team] {
                self.ai_shout(team, minute);
                continue;
            }
            let Some(t) = self.sheets[team].match_plan.touchline.clone().filter(|t| t.shouts) else { continue };
            if self.clock - self.last_shout[team] < touchline::SHOUT_EVERY() * 60.0 || self.shout_power(team) < 1.0 {
                continue;
            }
            let diff = self.effective_diff(team);
            let cards = self.stats[team].yellow + self.stats[team].red;
            let pick = if cards >= 3 && self.fire[team] > 0.2 {
                Some(Shout::CalmDown)
            } else if diff < 0 && minute >= 55.0 {
                Some(if self.fire[team] < 0.0 { Shout::FireUp } else { Shout::DemandMore })
            } else if diff > 0 && minute >= 75.0 {
                Some(Shout::Focus)
            } else if diff == 0 && self.mood[team] < -0.1 {
                Some(Shout::Encourage)
            } else if diff > 0 && self.mood[team] < 0.0 {
                Some(Shout::Praise)
            } else {
                None
            };
            let Some(mut shout) = pick else { continue };
            // A poor reader of the game sometimes shouts the wrong thing.
            let wrong = (100.0 - f64::from(t.skill.clamp(1, 100))) / 100.0 * f64::from(touchline::WRONG_SHOUT());
            if self.rng.chance(wrong) {
                shout = [Shout::Praise, Shout::DemandMore, Shout::FireUp, Shout::Encourage][self.rng.range_u32(0, 3) as usize];
            }
            let line = self.shout(team, shout, false);
            let word = match shout {
                Shout::Encourage => "encourages the players",
                Shout::Praise => "praises the players",
                Shout::DemandMore => "demands more",
                Shout::Rage => "loses it with the players",
                Shout::FireUp => "fires the players up",
                Shout::CalmDown => "tells the players to calm down",
                Shout::Focus => "calls for focus",
            };
            self.tactical_note(team, format!("{} {word}. {line}", t.who));
        }
    }

    /// An AI manager on the touchline: the same shouts a player's bench
    /// uses, by the same reading of the score, the clock and the mood.
    fn ai_shout(&mut self, team: usize, minute: f32) {
        if self.clock - self.last_shout[team] < touchline::SHOUT_EVERY() * 60.0 || self.shout_power(team) < 1.0 {
            return;
        }
        let diff = self.effective_diff(team);
        let cards = self.stats[team].yellow + self.stats[team].red;
        let pick = if cards >= 3 && self.fire[team] > 0.2 {
            Some(Shout::CalmDown)
        } else if diff < 0 && minute >= 55.0 {
            Some(if self.fire[team] < 0.0 { Shout::FireUp } else { Shout::DemandMore })
        } else if diff > 0 && minute >= 75.0 {
            Some(Shout::Focus)
        } else if diff == 0 && self.mood[team] < -0.1 {
            Some(Shout::Encourage)
        } else if diff > 0 && self.mood[team] < 0.0 {
            Some(Shout::Praise)
        } else {
            None
        };
        if let Some(shout) = pick {
            self.shout(team, shout, false);
        }
    }

    /// The bench's half-time talk for a side that hands it over.
    fn bench_talk(&mut self) {
        for team in 0..2 {
            if !self.manual[team] {
                // An AI manager's half-time talk, read from the score and
                // the mood in the dressing room.
                let diff = self.effective_diff(team);
                let shout = match diff {
                    d if d < 0 && self.mood[team] < -0.2 => Shout::Encourage,
                    d if d < 0 => Shout::DemandMore,
                    d if d > 0 && self.mood[team] > 0.3 => Shout::Focus,
                    d if d > 0 => Shout::Praise,
                    _ if self.mood[team] < -0.1 => Shout::Encourage,
                    _ => Shout::DemandMore,
                };
                self.shout_scaled(team, shout, true, touchline::TALK_WEIGHT());
                continue;
            }
            let Some(t) = self.sheets[team].match_plan.touchline.clone().filter(|t| t.talks) else { continue };
            let diff = self.effective_diff(team);
            let mut shout = match diff {
                d if d < 0 && self.mood[team] < -0.2 => Shout::Encourage,
                d if d < 0 => Shout::DemandMore,
                d if d > 0 => Shout::Focus,
                _ => Shout::Encourage,
            };
            let wrong = (100.0 - f64::from(t.skill.clamp(1, 100))) / 100.0 * f64::from(touchline::WRONG_SHOUT());
            if self.rng.chance(wrong) {
                shout = if diff < 0 { Shout::Praise } else { Shout::DemandMore };
            }
            let line = self.shout_scaled(team, shout, true, touchline::TALK_WEIGHT());
            self.tactical_note(team, format!("{} gives the half-time talk. {line}", t.who));
        }
    }

    /// An AI manager chasing a game swaps a holding player (or a spare CB, CM,
    /// or late full-back in shapes without a DM) for a forward from the bench,
    /// who takes the slot as an attacker.
    fn attacking_change(&mut self, team: usize) -> bool {
        let used: Vec<Id> = self.agents.iter().filter(|a| a.team == team).map(|a| a.player.id).collect();
        let forward = self.sheets[team]
            .bench
            .iter()
            .filter(|p| !used.contains(&p.id) && matches!(p.natural_position, ST | LW | RW | AM))
            .max_by(|a, b| sub_fit(a, a.natural_position).total_cmp(&sub_fit(b, b.natural_position)))
            .cloned();
        let Some(new) = forward else { return false };
        let on = self.on_pitch(team);
        let centre_backs = on.iter().filter(|&&i| self.agents[i].slot.position == CB).count();
        let mids = on.iter().filter(|&&i| matches!(self.agents[i].slot.position, DM | CM)).count();
        let minute = self.clock / 60.0;
        let off = on
            .iter()
            .copied()
            .filter(|&i| self.agents[i].slot.position == DM || (self.agents[i].slot.position == CB && centre_backs > 2))
            .min_by(|&a, &b| self.agents[a].fitness.total_cmp(&self.agents[b].fitness))
            .or_else(|| {
                if mids >= 2 {
                    on.iter()
                        .copied()
                        .filter(|&i| self.agents[i].slot.position == CM)
                        .min_by(|&a, &b| self.agents[a].fitness.total_cmp(&self.agents[b].fitness))
                } else {
                    None
                }
            })
            .or_else(|| {
                if minute >= 75.0 {
                    on.iter()
                        .copied()
                        .filter(|&i| matches!(self.agents[i].slot.position, LB | RB))
                        .min_by(|&a, &b| self.agents[a].fitness.total_cmp(&self.agents[b].fitness))
                } else {
                    None
                }
            });
        let Some(i) = off else { return false };
        let (off_name, on_name) = (self.agents[i].player.name.clone(), new.name.clone());
        self.bring_on(i, new);
        // The newcomer plays as a second striker in the replaced player's lane.
        let slot = self.agents[i].slot;
        let s = Slot { position: AM, x: (slot.x + 0.2).min(0.6), y: slot.y };
        self.agents[i].slot = s;
        self.agents[i].oop_slot = Slot { position: CM, x: (slot.x + 0.1).min(0.45), y: slot.y };
        self.agents[i].plan = SlotPlan::default_for(AM);
        self.agents[i].behaviour = behaviour_for(&self.agents[i].player, AM, CM, &self.agents[i].plan);
        self.plan_now = true;
        let name = self.sheets[team].short_name.clone();
        self.tactical_note(team, format!("{name} throw on {on_name} for {off_name} in search of a goal."));
        true
    }

    /// Replaces player `i` with the best bench player for their slot.
    fn substitute(&mut self, i: usize) -> bool {
        let team = self.agents[i].team;
        if self.subs_used[team] >= MAX_SUBS() {
            if self.agents[i].stats.injury_days.is_some() {
                self.agents[i].on_pitch = false;
                self.agents[i].minutes_to = Some(self.clock);
                self.walk_off(i);
            }
            return false;
        }
        let used: Vec<Id> = self.agents.iter().filter(|a| a.team == team).map(|a| a.player.id).collect();
        let pos = self.agents[i].slot.position;
        let bench = &self.sheets[team].bench;
        let pick = bench
            .iter()
            .filter(|p| !used.contains(&p.id))
            .filter(|p| (pos == GK) == (p.natural_position == GK))
            .max_by(|a, b| {
                let fa = sub_fit(a, pos);
                let fb = sub_fit(b, pos);
                fa.total_cmp(&fb)
            })
            .cloned();
        let Some(new) = pick else {
            if self.agents[i].stats.injury_days.is_some() {
                self.agents[i].on_pitch = false;
                self.agents[i].minutes_to = Some(self.clock);
                self.walk_off(i);
            }
            return false;
        };
        self.bring_on(i, new);
        true
    }

    /// Puts `new` on in place of agent `i`, keeping the slot and its role.
    fn bring_on(&mut self, i: usize, new: MatchPlayer) {
        let team = self.agents[i].team;
        self.subs_used[team] += 1;
        let old = self.agents[i].clone();
        let off_id = old.player.id;
        let on_id = new.id;
        // SubReluctance: a proud, hot-headed player who does not trust the boss
        // reacts badly if hauled off early while fit and uninjured.
        if old.player.sub_reluctant && old.stats.injury_days.is_none() && (self.clock / 60.0) < 68.0 && old.stats.rating >= 5.8 && !self.sub_clashes.contains(&off_id) {
            self.sub_clashes.push(off_id);
            self.mood[team] = (self.mood[team] - 0.06).clamp(-1.0, 1.0);
            let off_name = old.player.name.clone();
            self.tactical_note(team, format!("{off_name} storms past the bench, refusing the handshake after being taken off early!"));
        }
        let (lift, legs) = self.take_prep(team, on_id);
        // Keep the leaving player's line in a shadow agent for the stats.
        let mut shadow = old.clone();
        shadow.on_pitch = false;
        shadow.minutes_to = Some(self.clock);
        shadow.team = team;
        self.agents.push(shadow);
        let a = &mut self.agents[i];
        a.fitness = (new.condition.clamp(0.3, 1.0) - legs).max(0.3);
        a.burst = energy_cap(a.fitness);
        a.burst_cd = 0.0;
        a.want_burst = false;
        a.overdrafting = false;
        a.player = new;
        a.scan = Default::default();
        a.yellow = 0;
        a.stats = Line { rating: 6.0, ..Line::default() };
        a.minutes_from = self.clock;
        a.minutes_to = None;
        a.beaten_timer = 0.0;
        a.tackle_cd = 0.0;
        a.mood = lift;
        a.busy = 0.0;
        a.dive = None;
        a.run = 0.0;
        a.traits = trait_bits(&a.player);
        let slot_idx = i % 11;
        let sub_pos = a.slot.position;
        let sub_oop_pos = a.oop_slot.position;
        if let Some(pers) = self.sheets[team].personalized.iter().rev().find(|p| p.player == on_id && p.position == sub_pos) {
            a.plan = pers.plan.valid_for_shape(sub_pos, sub_oop_pos);
        } else if let Some(base_plan) = self.sheets[team].position_plans.get(slot_idx) {
            a.plan = base_plan.valid_for_shape(sub_pos, sub_oop_pos);
        }
        a.behaviour = behaviour_for(&a.player, a.slot.position, a.oop_slot.position, &a.plan);
        a.eff = a.player.attributes.clone();
        self.pds_sub_on(i);
        self.stoppage += 15.0;
        self.push_event(team as u8, EventKind::Substitution { off: off_id, on: on_id });
    }

    /// What a substitute brings on with him from the bench: the mood from a
    /// warm-up and a word before going on, and the energy a very long
    /// warm-up cost. Nothing for a player nobody got ready.
    fn take_prep(&mut self, team: usize, id: Id) -> (f32, f32) {
        let Some(k) = self.bench_prep.iter().position(|p| usize::from(p.team) == team && p.id == id) else { return (0.0, 0.0) };
        let p = self.bench_prep.remove(k);
        let warm = p.warm_from.map(|t| ((self.clock - t) / 60.0).max(0.0)).unwrap_or(0.0);
        let sharp = SUB_WARM_LIFT() * (warm / SUB_WARM_MINUTES()).min(1.0);
        let legs = if warm > SUB_WARM_TOO_LONG() { 0.03 } else { 0.0 };
        ((p.lift + sharp).clamp(-0.6, 0.8), legs)
    }

    fn prep_mut(&mut self, team: usize, id: Id) -> &mut SubPrep {
        if let Some(k) = self.bench_prep.iter().position(|p| usize::from(p.team) == team && p.id == id) {
            return &mut self.bench_prep[k];
        }
        self.bench_prep.push(SubPrep { team: team as u8, id, warm_from: None, lift: 0.0, briefed: None });
        self.bench_prep.last_mut().expect("just pushed")
    }

    /// A free bench player of `team`, or an error saying why not.
    fn free_sub(&self, team: usize, id: Id) -> Result<String, String> {
        if self.agents.iter().any(|a| a.team == team && a.player.id == id) {
            return Err("that player has already played".into());
        }
        self.sheets[team].bench.iter().find(|p| p.id == id).map(|p| p.name.clone()).ok_or_else(|| "that player is not on the bench".into())
    }

    // ----- result -------------------------------------------------------------------

    fn penalty_shootout(&mut self) -> (u8, u8) {
        let mut score = [0u8; 2];
        let mut takers: [Vec<usize>; 2] = [0, 1].map(|t| {
            let mut v = self.on_pitch(t).to_vec();
            v.sort_by(|&a, &b| {
                (self.attr(b, |x| x.finishing) + self.attr(b, |x| x.composure)).total_cmp(&(self.attr(a, |x| x.finishing) + self.attr(a, |x| x.composure)))
            });
            // The manager's order first.
            let order = self.sheets[t].takers.penalty_list();
            let mut first: Vec<usize> = order.iter().filter_map(|id| v.iter().copied().find(|&i| self.agents[i].player.id == *id)).collect();
            v.retain(|i| !first.contains(i));
            first.extend(v);
            first
        });
        // Law 10 (reduce to equate): if one team has fewer eligible players due to
        // sendings-off or injuries, the larger team trims its list to match.
        let eq = takers[0].len().min(takers[1].len());
        if eq == 0 {
            return (0, 0);
        }
        for list in &mut takers {
            list.truncate(eq);
        }
        let mut taken = [0u8; 2];
        let mut round = 0;
        'shootout: loop {
            for team in 0..2 {
                let list = &takers[team];
                let k = list[round % list.len()];
                // Technique, nerve and legs after 120 minutes all count.
                let a = &self.agents[k];
                let p = 0.6
                    + 0.08 * self.attr(k, |a| a.finishing)
                    + 0.1 * self.attr(k, |a| a.penalty_taking)
                    + 0.08 * self.attr(k, |a| a.composure)
                    + 0.05 * (a.fitness - 0.6)
                    + 0.03 * a.mood;
                // A keeper who has studied the takers (set-piece work) guesses better.
                let prep = 0.9 + 0.1 * self.sheets[1 - team].drill.set_pieces;
                let gk = self.keeper(1 - team).map(|g| self.attr(g, |a| a.reflexes)).unwrap_or(0.0) * prep;
                if self.rng.chance(f64::from(p - 0.12 * gk)) {
                    score[team] += 1;
                }
                taken[team] += 1;
                if round < 5 {
                    let rem0 = 5 - taken[0];
                    let rem1 = 5 - taken[1];
                    if score[0] > score[1] + rem1 || score[1] > score[0] + rem0 {
                        break 'shootout;
                    }
                }
            }
            round += 1;
            if round >= 5 && score[0] != score[1] {
                break;
            }
            if round >= 30 {
                let winner = usize::from(self.rng.chance(0.5));
                score[winner] += 1;
                break;
            }
        }
        (score[0], score[1])
    }

    fn finish(mut self) -> MatchOutcome {
        let penalties = if self.cond.knockout && self.cond.tie_level(self.goals[0], self.goals[1]) {
            let p = self.penalty_shootout();
            self.push_event(2, EventKind::Penalties { home: p.0, away: p.1 });
            Some(p)
        } else {
            None
        };
        let total: f32 = self.possession_time.iter().sum::<f32>().max(1.0);
        for t in 0..2 {
            self.stats[t].possession = (self.possession_time[t] / total * 100.0).round();
            self.stats[t].xg = (self.stats[t].xg * 100.0).round() / 100.0;
        }
        let end = self.clock;
        let goals = self.goals;
        let mut players: Vec<PlayerMatchStats> = Vec::new();
        for a in &self.agents {
            let rating = match_rating(a, goals);
            let minutes = ((a.minutes_to.unwrap_or(end) - a.minutes_from) / 60.0).round().max(0.0) as u16;
            players.push(PlayerMatchStats {
                id: a.player.id,
                team: a.team as u8,
                minutes,
                rating: (rating.clamp(3.0, 10.0) * 10.0).round() / 10.0,
                goals: a.stats.goals,
                assists: a.stats.assists,
                yellow: a.yellow.min(2),
                red: a.stats.red,
                injury_days: a.stats.injury_days,
                condition_after: a.fitness,
            });
        }
        let extra_time = self.period > 2;
        let replay = if self.record {
            let slot_players: Vec<Id> = self.sheets.iter().flat_map(|s| s.starters.iter().map(|p| p.id)).collect();
            Some(Replay {
                fps: 1.0 / (DT * FRAME_EVERY as f32),
                pitch_length: self.cond.pitch_length,
                pitch_width: self.cond.pitch_width,
                frame_len: 3 + 2 * 22,
                frames: std::mem::take(&mut self.frames),
                fine: std::mem::take(&mut self.fine),
                periods: std::mem::take(&mut self.periods),
                ball_state: std::mem::take(&mut self.ball_state),
                motion: std::mem::take(&mut self.motion),
                condition: std::mem::take(&mut self.condition),
                moves: std::mem::take(&mut self.moves),
                scans: std::mem::take(&mut self.scans),
                slot_players,
            })
        } else {
            None
        };
        let mut an = std::mem::take(&mut self.an);
        an.finish();
        MatchOutcome {
            home_goals: goals[0],
            away_goals: goals[1],
            extra_time,
            penalties,
            events: std::mem::take(&mut self.events),
            stats: self.stats.clone(),
            players,
            replay,
            analysis: Some(Box::new(an)),
            pds: std::mem::take(&mut self.pds_marks),
            notes: std::mem::take(&mut self.notes),
            sub_clashes: std::mem::take(&mut self.sub_clashes),
        }
    }
}

// ----- live matches ----------------------------------------------------------------

/// A touchline shout or a team talk.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Shout {
    Encourage,
    Praise,
    DemandMore,
    FireUp,
    CalmDown,
    Focus,
    /// Losing it: swearing and abuse at the players. A jolt when they are
    /// losing and playing badly, resented otherwise.
    Rage,
}

/// A change the manager makes during a match.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum MatchCommand {
    Substitute {
        off: Id,
        on: Id,
    },
    /// Several substitutions at once, applied together or not at all.
    /// Each pair is (player off, player on).
    Substitutions {
        pairs: Vec<(Id, Id)>,
    },
    Instructions {
        instructions: Instructions,
    },
    /// Role, duty and instructions for the player now in a slot.
    Plan {
        player: Id,
        plan: SlotPlan,
    },
    /// A new shape: `assignment[k]` is the on-pitch player for slot `k`.
    Formation {
        formation: String,
        assignment: Vec<Option<Id>>,
        plans: Vec<SlotPlan>,
        /// A custom in-possession shape; empty uses `formation`.
        #[serde(default)]
        shape: Vec<Slot>,
        #[serde(default)]
        oop_formation: Option<String>,
        #[serde(default)]
        oop_shape: Vec<Slot>,
    },
    /// New opposition instructions.
    Opposition {
        opposition: Vec<crate::tactics::OppInstruction>,
    },
    /// New set-piece routines and marking.
    SetPieces {
        set_pieces: crate::tactics::SetPieces,
    },
    Takers {
        takers: crate::tactics::SetPieceTakers,
    },
    Shout {
        shout: Shout,
        team_talk: bool,
    },
    /// A word with one player (usually at half-time).
    Talk {
        player: Id,
        shout: Shout,
    },
    /// Tell a substitute to start warming up, or to sit back down.
    WarmUp {
        player: Id,
        on: bool,
    },
    /// A word with a substitute before he comes on. `lift` (-0.5 to 0.6) is
    /// how it lands, decided by the career rules from who he is; it takes
    /// effect when he comes on.
    Brief {
        player: Id,
        shout: Shout,
        lift: f32,
    },
    /// Talking on after the players have stopped listening: it grates on the
    /// team, one player on the pitch, or a substitute.
    Grate {
        player: Option<Id>,
    },
    /// Someone else speaks to the team in a team talk (the captain, a senior
    /// player or a coach). `power` (0 to 1) is how much his words carry.
    Rally {
        shout: Shout,
        power: f32,
    },
    /// An AI-led talk or typed shout: the language model judged how it
    /// lands and the career rules capped it. Changes to team mood, fire and
    /// focus, and to single players' moods (all on the -1..+1 scale; a
    /// substitute's change waits until he comes on). `tone` is how the model
    /// read the words. A touchline shout still lands only in part when the
    /// last one was recent.
    Verdict {
        tone: Shout,
        team_talk: bool,
        mood: f32,
        fire: f32,
        focus: f32,
        #[serde(default)]
        players: Vec<(Id, f32)>,
    },
    /// Something on the touchline (the manager rowing with the officials,
    /// the other bench or the crowd) moved a side's mood, fire and focus a
    /// little (-1..+1 scale, already capped by the career rules). Not a
    /// shout: the shout clock and the shout marks are untouched.
    Nudge {
        mood: f32,
        fire: f32,
        focus: f32,
    },
    /// A ready-made change on top of the current instructions.
    Preset {
        preset: PlanPreset,
    },
    /// Back to the instructions the side started the match with.
    Revert,
    /// A new match plan for the rest of the match.
    MatchPlan {
        plan: crate::tactics::MatchPlan,
    },
    /// Hand the touchline to the assistant, or take it back.
    Delegate {
        on: bool,
    },
    /// A quick order to one player (man-mark, shoot on sight...).
    Order {
        player: Id,
        order: crate::tactics::PlayerOrder,
    },
    /// Switch one of the bench's jobs (substitutions, shouts, the half-time
    /// talk) on or off for the rest of the match.
    Bench {
        subs: Option<bool>,
        shouts: Option<bool>,
        talks: Option<bool>,
    },
}

/// A moment for the commentary that is not a [`MatchEvent`].
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum NoteKind {
    Foul {
        offender: Id,
        victim: Id,
    },
    /// A free kick close enough to shoot from.
    FreeKick {
        taker: Id,
    },
    Penalty {
        taker: Id,
    },
    Corner {
        taker: Id,
    },
    /// A change from a match plan or the assistant.
    Tactical {
        text: String,
    },
    /// The flag goes up. `chance` when the player was through on goal.
    /// `line` is the offside line in metres along the pitch when the ball
    /// was played, and `pass_frame` the replay frame of that pass.
    Offside {
        player: Id,
        chance: bool,
        #[serde(default)]
        line: f32,
        #[serde(default)]
        pass_frame: u32,
    },
    /// A shot comes back off the post or the bar.
    Woodwork {
        player: Id,
        bar: bool,
    },
    /// The referee blows to start play from the centre spot (each half, and
    /// after every goal).
    KickOff,
    /// The referee waves play on after a foul: the fouled side keeps the ball.
    Advantage {
        offender: Id,
        victim: Id,
    },
    /// A shout for a penalty that the referee turns down.
    PenaltyWaved {
        victim: Id,
    },
    /// A goal struck off after a VAR review (marginal offside or foul in build-up).
    VarDisallowed {
        scorer: Id,
        reason: String,
    },
    /// A cynical professional foul to stop a dangerous counter-attack.
    TacticalFoul {
        offender: Id,
        victim: Id,
    },
    /// A trailing goalkeeper sprints up into the opposition box for a late corner.
    KeeperUp {
        keeper: Id,
    },
    /// A throw-in awarded to `team`.
    ThrowIn {
        taker: Id,
        long: bool,
    },
    /// A goal kick awarded to `team`.
    GoalKick {
        taker: Id,
    },
    // ---- U5 Signature Football Moves ----
    /// A crisp one-two (give-and-go) wall pass slicing past markers.
    OneTwo {
        passer: Id,
        partner: Id,
    },
    /// A risky under-hit pass that leaves a teammate immediately clattered.
    HospitalPass {
        passer: Id,
        victim: Id,
    },
    /// A flair nutmeg slipped through a defender's legs.
    Nutmeg {
        attacker: Id,
        defender: Id,
    },
    /// Disciplined defensive shepherding forcing the attacker wide / onto weak foot.
    Shepherding {
        defender: Id,
        attacker: Id,
    },
    /// A player throws himself full length to head a low ball: at goal, or
    /// away from his own.
    DivingHeader {
        player: Id,
    },
    /// A glancing near-post flick-on header across the face of goal.
    NearPostFlick {
        flicker: Id,
        target: Id,
    },
    /// A daring Panenka chipped penalty down the centre.
    Panenka {
        taker: Id,
        scored: bool,
    },
    /// An Olympic goal curled directly in from the corner flag.
    OlympicGoal {
        taker: Id,
    },
    /// A third-man run: lay-off and immediate release to a runner in behind.
    ThirdManRun {
        passer: Id,
        layoff: Id,
        runner: Id,
    },
    /// A clever dummy / step-over leave letting the ball run to a teammate.
    DummyLeave {
        dummy: Id,
        receiver: Id,
    },
    /// A curling outside-of-the-boot trivela pass or cross.
    Trivela {
        passer: Id,
        target: Id,
    },
    /// A 40m+ Hollywood diagonal switch of play to the far touchline.
    SwitchOfPlay {
        passer: Id,
        target: Id,
    },
    /// A cheeky backheel lay-off in the final third.
    Backheel {
        passer: Id,
        target: Id,
    },
    /// A sharp Cruyff turn / chop-back sending a defender sliding past.
    CruyffTurn {
        attacker: Id,
        defender: Id,
    },
    /// Late-game shielding near the corner flag to burn clock.
    CornerShielding {
        player: Id,
    },
    /// A high-xG byline cut-back pulled across to the penalty spot.
    CutBack {
        passer: Id,
        target: Id,
    },
    /// A delicate chip / lob over a rushing goalkeeper.
    ChipShot {
        shooter: Id,
    },
    /// An acrobatic bicycle / overhead kick attempt.
    BicycleKick {
        shooter: Id,
    },
    /// An ultra-rare scorpion kick / backheel volley attempt.
    ScorpionKick {
        shooter: Id,
    },
    /// A quick free kick taken before the defence can set its wall.
    QuickFreeKick {
        taker: Id,
        target: Id,
    },
    /// A low daisy-cutter free kick under a jumping wall (or blocked by a draft excluder).
    UnderWallFreeKick {
        taker: Id,
        blocked_by_excluder: bool,
    },
    /// A heroic last-ditch goal-line clearance by an outfield defender.
    GoalLineClearance {
        defender: Id,
    },
    /// A coordinated defensive line step-up catching the attacker offside.
    OffsideTrap {
        line_leader: Id,
        caught: Id,
    },
    /// A sweeper-keeper racing outside the box to clear danger.
    SweeperClearance {
        keeper: Id,
    },
    /// A sensational double save by the goalkeeper in quick succession.
    DoubleSave {
        keeper: Id,
    },
    /// Quick half-volley or rapid throw counter-attack distribution by the keeper.
    QuickCounterDist {
        keeper: Id,
        target: Id,
    },
    /// Simulation / diving in the box (booked for diving or controversial call).
    Simulation {
        player: Id,
        booked: bool,
    },
    /// A cynical shirt pull in midfield to halt a break.
    ShirtPull {
        offender: Id,
        victim: Id,
    },
    /// Goalkeeper mind games before a penalty kick.
    KeeperMindGames {
        keeper: Id,
        taker: Id,
    },
}

/// Something the assistant suggests during a match.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Suggestion {
    pub text: String,
    /// A ready-made change that carries it out, if there is one.
    pub preset: PlanPreset,
    /// The player it is about, if any.
    pub player: Option<Id>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Note {
    pub minute: u16,
    pub stoppage: u16,
    /// The team the note is about (the fouling side for a foul).
    pub team: u8,
    pub frame: u32,
    pub kind: NoteKind,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum IncidentKind {
    Injury,
    Red,
}

/// Play stopped for something the manager should deal with.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Incident {
    pub kind: IncidentKind,
    pub team: u8,
    pub player: Id,
}

/// One player's match so far.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct LivePlayer {
    pub id: Id,
    pub team: u8,
    /// Shirt number.
    pub number: u8,
    /// Index into the replay's 22 player slots, or `None` once off the pitch.
    pub slot: Option<u8>,
    pub position: Position,
    /// Role in possession.
    pub role: crate::tactics::Role,
    /// Role out of possession.
    pub oop_role: crate::tactics::Role,
    /// Phase-specific in-possession duty, if explicitly set on the slot plan.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ip_duty: Option<crate::tactics::IpDuty>,
    /// Targeted out-of-possession duty (CBs and Sweeper Keeper), if explicitly set.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub oop_duty: Option<crate::tactics::OopDuty>,
    pub instructions: crate::tactics::PlayerInstructions,
    /// Custom or legend role layered on top of `role`, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub custom: Option<crate::tactics::CustomRole>,
    /// Where the player's slot stands in and out of possession.
    pub ip_slot: Slot,
    pub oop_slot: Slot,
    pub on_pitch: bool,
    /// Match fitness (condition), 0 to 1.
    pub fitness: f32,
    /// Short-burst explosive energy, 0 to `energy_cap`.
    pub energy: f32,
    /// Maximum energy this player can currently refill to.
    pub energy_cap: f32,
    /// True when energy is empty and the player is pushing through on overdraft.
    #[serde(default)]
    pub overdrafting: bool,
    pub rating: f32,
    pub goals: u8,
    pub assists: u8,
    pub yellow: u8,
    pub red: bool,
    pub injured: bool,
    pub minutes: u16,
    /// Performance Dynamics states that started during the match.
    #[serde(default)]
    pub states: Vec<crate::pds::Kind>,
    /// Player-specific match mood offset from talks/shouts (-1 to 1).
    #[serde(default)]
    pub mood: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct LiveSnapshot {
    pub minute: u16,
    pub stoppage: u16,
    pub period: u8,
    pub score: [u8; 2],
    pub stats: [TeamStats; 2],
    pub players: Vec<LivePlayer>,
    pub subs_used: [u8; 2],
    pub max_subs: u8,
    pub formation: [String; 2],
    pub instructions: [Instructions; 2],
    pub mood: [f32; 2],
    /// Team aggression/fire from talks and shouts (-1 to 1).
    #[serde(default)]
    pub fire: [f32; 2],
    /// Team concentration/focus from talks and shouts (0 to 1).
    #[serde(default)]
    pub focus: [f32; 2],
    /// Share of a shout's effect if a side shouted now, 0.35 to 1.
    pub shout_power: [f32; 2],
    /// Seconds until a side's next shout has full effect (0 if it already does).
    pub shout_ready_in: [f32; 2],
    /// Player on the ball, if anyone.
    pub holder: Option<Id>,
    /// Replay frame this snapshot belongs to.
    pub frame: u32,
    /// What the assistant suggests to each side.
    #[serde(default)]
    pub suggestions: [Vec<Suggestion>; 2],
    /// The assistant runs the touchline for a side.
    #[serde(default)]
    pub delegated: [bool; 2],
    /// Each side's match plan rules that are in force now.
    #[serde(default)]
    pub plan_active: [Vec<bool>; 2],
    /// Each side's match plan.
    #[serde(default)]
    pub plans: [crate::tactics::MatchPlan; 2],
    /// Shouts and talks given so far, oldest first.
    #[serde(default)]
    pub shouts: Vec<ShoutMark>,
    /// Substitutes being got ready: warming up or spoken to.
    #[serde(default)]
    pub bench_prep: Vec<BenchPrep>,
    /// Orders given to single players so far, oldest first.
    #[serde(default)]
    pub orders: Vec<OrderMark>,
}

/// A substitute being got ready by a human manager.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SubPrep {
    pub team: u8,
    pub id: Id,
    /// Match clock when he started warming up.
    pub warm_from: Option<f32>,
    /// Mood he brings on from the word he had.
    pub lift: f32,
    pub briefed: Option<Shout>,
}

/// What the screen shows of a substitute being got ready.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct BenchPrep {
    pub team: u8,
    pub player: Id,
    /// Minutes he has been warming up, while he is.
    pub warming: Option<u16>,
    /// Fully warm and sharp.
    pub ready: bool,
    /// The tone of the word he had before coming on, if any.
    pub briefed: Option<Shout>,
}

/// What a step of a live match produced.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct LiveChunk {
    /// New replay frames, in the replay's layout.
    #[serde(with = "replay_codec::positions")]
    pub frames: Vec<i16>,
    /// Three centimetre samples (ball xyz + 22 player xy pairs) ending on
    /// each legacy frame. Empty on recordings made before this track.
    #[serde(default, skip_serializing_if = "Vec::is_empty", with = "replay_codec::positions")]
    pub fine: Vec<i16>,
    #[serde(default)]
    #[serde(with = "replay_codec::possession")]
    pub ball_state: Vec<u8>,
    #[serde(default)]
    #[serde(with = "replay_codec::motion")]
    pub motion: Vec<u8>,
    /// Every ten frames, fitness and remaining burst as percentages of
    /// capacity for each slot. Bit 7 of burst indicates overdraft.
    #[serde(default, skip_serializing_if = "Vec::is_empty", with = "replay_codec::condition")]
    pub condition: Vec<u8>,
    #[serde(default)]
    pub moves: Vec<Move>,
    #[serde(default)]
    pub scans: Vec<[u32; 3]>,
    /// Index of the first new frame.
    pub first_frame: u32,
    pub events: Vec<MatchEvent>,
    /// Commentary notes since the last step.
    pub notes: Vec<Note>,
    pub periods: Vec<PeriodMark>,
    pub snapshot: LiveSnapshot,
    /// A period just ended (half-time, or before extra time).
    pub at_break: bool,
    /// Play stopped for an injury or a sending-off.
    pub incident: Option<Incident>,
    pub finished: bool,
    /// Each change of the 22 slots' positions during the step (a
    /// substitution, a change of shape, a sending-off): the first frame it
    /// shows in, and every slot's position from then on (`None` with nobody
    /// on the pitch there). Read in-process only, so not sent on.
    #[serde(skip)]
    pub shapes: Vec<(u32, SlotPositions)>,
}

/// The position of each of the 22 replay slots, by side, or `None` with
/// nobody on the pitch in it.
pub type SlotPositions = [[Option<Position>; 11]; 2];

/// A match that runs step by step, so a manager can change things as it
/// goes. Without commands it plays out exactly like [`simulate`].
pub struct LiveMatch {
    e: Engine,
    /// The sides a human manages (whether or not they handed over).
    human: [bool; 2],
    finished: bool,
    frames_sent: usize,
    events_sent: usize,
    notes_sent: usize,
    periods_sent: usize,
    /// Every touchline shout and one-to-one talk so far, for the pitch view.
    shouts: Vec<ShoutMark>,
    /// Orders given to single players, and each player's instructions from
    /// before his first order (to go back to).
    orders: Vec<OrderMark>,
    order_base: Vec<(u8, Id, crate::tactics::PlayerInstructions)>,
    /// Reckless dark-arts orders given (or refused), evaluated for post-match FA scandal fallout.
    scandal_orders: Vec<ScandalOrder>,
}

/// Record of an extreme dark-arts order (accepted or morally refused) during a live match.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ScandalOrder {
    pub team: u8,
    pub player: Id,
    pub target: Id,
    pub minute: u16,
    pub refused: bool,
}

/// An order given to one player during a live match.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct OrderMark {
    pub team: u8,
    pub player: Id,
    pub order: crate::tactics::PlayerOrder,
    pub minute: u16,
}

/// A shout or a talk given during a live match, so the pitch can show it.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ShoutMark {
    pub team: u8,
    pub shout: Shout,
    /// Replay frame at which it was given.
    pub frame: u32,
    /// The player spoken to, for a one-to-one talk; `None` for the whole team.
    pub player: Option<Id>,
    /// Given in a team talk at a break rather than from the touchline.
    pub team_talk: bool,
}

impl LiveMatch {
    /// `manual` marks the sides a human manages: no automatic fatigue
    /// substitutions, and play stops for an injury so the manager can act.
    /// The assistant replaces an injured player only if the manager has not
    /// done so within `INJURY_GRACE` seconds.
    pub fn new(home: TeamSheet, away: TeamSheet, cond: MatchConditions, manual: [bool; 2]) -> Self {
        let mut e = Engine::new(home, away, cond, true);
        // A side that hands the touchline to the assistant is run like an AI side.
        e.manual = [0, 1].map(|t| manual[t] && !e.sheets[t].match_plan.delegate);
        e.keep_notes = true;
        e.mark_period();
        LiveMatch {
            e,
            human: manual,
            finished: false,
            frames_sent: 0,
            events_sent: 0,
            notes_sent: 0,
            periods_sent: 0,
            shouts: Vec::new(),
            orders: Vec::new(),
            order_base: Vec::new(),
            scandal_orders: Vec::new(),
        }
    }

    pub fn scandal_orders(&self) -> &[ScandalOrder] {
        &self.scandal_orders
    }

    pub fn finished(&self) -> bool {
        self.finished
    }

    pub fn fps(&self) -> f32 {
        1.0 / (DT * FRAME_EVERY as f32)
    }

    pub fn frame_len(&self) -> usize {
        3 + 2 * 22
    }

    pub fn sheets(&self) -> &[TeamSheet; 2] {
        &self.e.sheets
    }

    /// Everything that has happened so far (the engine may run a little
    /// ahead of the picture).
    pub fn events(&self) -> &[MatchEvent] {
        &self.e.events
    }

    /// The analysis so far: positions, passes, shots and actions.
    pub fn analysis(&self) -> MatchAnalysis {
        let mut a = self.e.an.clone();
        a.finish();
        a
    }

    /// Plays up to `seconds` of match time, stopping early at a break.
    pub fn advance(&mut self, seconds: f32) -> LiveChunk {
        let target = self.e.clock + seconds.max(0.0);
        let mut at_break = false;
        let mut incident = None;
        let mut shape = self.slot_positions();
        let mut shapes = Vec::new();
        while !self.finished && self.e.clock < target {
            let at = (self.e.frames.len() / self.frame_len()) as u32;
            self.e.tick();
            let now = self.slot_positions();
            if now != shape {
                // A frame is written at the end of a tick, so the change
                // shows from this tick's frame on.
                shapes.push((at, now));
                shape = now;
            }
            if let Some(i) = self.e.halt.take() {
                incident = Some(i);
                break;
            }
            if self.e.time_up() {
                let ended = self.e.period;
                if !self.e.end_period() {
                    self.finished = true;
                } else if ended == 1 || ended == 2 {
                    at_break = true;
                    break;
                }
            }
        }
        let fl = self.frame_len();
        let first_frame = (self.frames_sent / fl) as u32;
        let frames = self.e.frames[self.frames_sent..].to_vec();
        self.frames_sent = self.e.frames.len();
        let events = self.e.events[self.events_sent..].to_vec();
        self.events_sent = self.e.events.len();
        let notes = self.e.notes[self.notes_sent..].to_vec();
        self.notes_sent = self.e.notes.len();
        let periods = self.e.periods[self.periods_sent..].to_vec();
        self.periods_sent = self.e.periods.len();
        let from = first_frame as usize;
        let fine = self.e.fine[from * FINE_STRIDE..].to_vec();
        let ball_state = self.e.ball_state[from..].to_vec();
        let motion = self.e.motion[from * MOTION_STRIDE..].to_vec();
        let condition = self.e.condition[presentation::condition_bytes(from)..].to_vec();
        let start = self.e.moves.partition_point(|m| m.frame < first_frame);
        let end = self.e.moves.partition_point(|m| m.frame < self.e.ball_state.len() as u32);
        let moves = self.e.moves[start..end].to_vec();
        let from_scan = self.e.scans.partition_point(|s| s[0] < first_frame);
        let scans = self.e.scans[from_scan..].to_vec();
        LiveChunk {
            frames, fine, ball_state, motion, condition, moves, scans, first_frame, events, notes, periods,
            snapshot: self.snapshot(), at_break, incident, finished: self.finished, shapes,
        }
    }

    /// Where each replay slot plays now (as [`LivePlayer::position`] gives it).
    pub fn slot_positions(&self) -> SlotPositions {
        let mut out = [[None; 11]; 2];
        for (k, a) in self.e.agents.iter().take(22).enumerate() {
            if a.on_pitch {
                out[k / 11][k % 11] = Some(a.slot.position);
            }
        }
        out
    }

    pub fn snapshot(&self) -> LiveSnapshot {
        let e = &self.e;
        let (minute, stoppage) = e.minute();
        let total: f32 = e.possession_time.iter().sum::<f32>().max(1.0);
        let mut stats = e.stats.clone();
        for (t, st) in stats.iter_mut().enumerate() {
            st.possession = (e.possession_time[t] / total * 100.0).round();
            st.xg = (st.xg * 100.0).round() / 100.0;
        }
        let players = e
            .agents
            .iter()
            .enumerate()
            .map(|(k, a)| LivePlayer {
                id: a.player.id,
                team: a.team as u8,
                number: a.player.number,
                slot: if k < 22 && a.on_pitch { Some(k as u8) } else { None },
                position: a.slot.position,
                role: a.plan.role,
                oop_role: a.plan.oop(a.oop_slot.position),
                ip_duty: a.plan.ip_duty,
                oop_duty: a.plan.oop_duty,
                instructions: a.plan.instructions.clone(),
                custom: a.plan.custom.clone(),
                ip_slot: a.slot,
                oop_slot: a.oop_slot,
                on_pitch: a.on_pitch,
                fitness: a.fitness,
                energy: a.burst,
                energy_cap: energy_cap(a.fitness),
                overdrafting: a.overdrafting,
                rating: (match_rating(a, e.goals).clamp(3.0, 10.0) * 10.0).round() / 10.0,
                goals: a.stats.goals,
                assists: a.stats.assists,
                yellow: a.yellow.min(2),
                red: a.stats.red,
                injured: a.stats.injury_days.is_some(),
                minutes: ((a.minutes_to.unwrap_or(e.clock) - a.minutes_from) / 60.0).round().max(0.0) as u16,
                states: if a.on_pitch { e.live_tags(k) } else { Vec::new() },
                mood: a.mood,
            })
            .collect();
        LiveSnapshot {
            minute,
            stoppage,
            period: e.period,
            score: e.goals,
            stats,
            players,
            subs_used: e.subs_used,
            max_subs: MAX_SUBS(),
            formation: [e.sheets[0].formation.clone(), e.sheets[1].formation.clone()],
            instructions: [e.sheets[0].instructions.clone(), e.sheets[1].instructions.clone()],
            mood: e.mood,
            fire: e.fire,
            focus: e.focus,
            shout_power: [e.shout_power(0), e.shout_power(1)],
            shout_ready_in: [0, 1].map(|t| (e.last_shout[t] + SHOUT_GAP() - e.clock).max(0.0)),
            holder: match e.ball {
                Ball::Held(c) if e.guard != Some(c) => Some(e.agents[c].player.id),
                _ => None,
            },
            frame: (e.frames.len() / self.frame_len()) as u32,
            suggestions: [e.suggestions(0), e.suggestions(1)],
            delegated: [0, 1].map(|t| self.human[t] && !e.manual[t]),
            plan_active: e.plan_active.clone(),
            plans: [e.sheets[0].match_plan.clone(), e.sheets[1].match_plan.clone()],
            shouts: self.shouts.clone(),
            orders: self.orders.clone(),
            bench_prep: e
                .bench_prep
                .iter()
                .map(|p| {
                    let warm = p.warm_from.map(|t| ((e.clock - t) / 60.0).max(0.0));
                    BenchPrep {
                        team: p.team,
                        player: p.id,
                        warming: warm.map(|w| w.floor() as u16),
                        ready: warm.is_some_and(|w| w >= SUB_WARM_MINUTES()),
                        briefed: p.briefed,
                    }
                })
                .collect(),
        }
    }

    /// Logs a manager's touchline yellow or red card into match stats and
    /// the live commentary ticker.
    pub fn record_manager_card(&mut self, team: usize, red: bool, manager_name: &str) {
        if self.finished {
            return;
        }
        let who = if manager_name.trim().is_empty() { "The manager" } else { manager_name.trim() };
        if red {
            self.e.stats[team].red += 1;
            self.e.tactical_note(team, format!("RED CARD ON THE TOUCHLINE! {who} has been sent to the stands!"));
        } else {
            self.e.stats[team].yellow += 1;
            self.e.tactical_note(team, format!("Manager booked: {who} is shown a yellow card on the touchline."));
        }
    }

    /// Applies a manager's change for `team`; returns a line for the match
    /// report (the players' reaction to a shout, for example).
    pub fn command(&mut self, team: usize, cmd: MatchCommand) -> Result<String, String> {
        if self.finished {
            return Err("the match is over".into());
        }
        let frame = (self.e.frames.len() / self.frame_len()) as u32;
        let e = &mut self.e;
        match cmd {
            MatchCommand::Substitute { off, on } => {
                if e.subs_used[team] >= MAX_SUBS() {
                    return Err("no substitutions left".into());
                }
                let i = e.agents.iter().position(|a| a.team == team && a.on_pitch && a.player.id == off).ok_or("that player is not on the pitch")?;
                let used: Vec<Id> = e.agents.iter().filter(|a| a.team == team).map(|a| a.player.id).collect();
                if used.contains(&on) {
                    return Err("that player has already played".into());
                }
                let new = e.sheets[team].bench.iter().find(|p| p.id == on).cloned().ok_or("that player is not on the bench")?;
                let (name_off, name_on) = (e.agents[i].player.name.clone(), new.name.clone());
                e.bring_on(i, new);
                Ok(format!("{name_on} replaces {name_off}."))
            }
            MatchCommand::Substitutions { pairs } => {
                if pairs.is_empty() {
                    return Err("no substitutions chosen".into());
                }
                let left = MAX_SUBS().saturating_sub(e.subs_used[team]) as usize;
                if pairs.len() > left {
                    return Err(format!("only {left} substitution{} left", if left == 1 { " is" } else { "s are" }));
                }
                let used: Vec<Id> = e.agents.iter().filter(|a| a.team == team).map(|a| a.player.id).collect();
                let mut plan: Vec<(usize, MatchPlayer)> = Vec::new();
                let (mut offs, mut ons): (Vec<Id>, Vec<Id>) = (Vec::new(), Vec::new());
                for &(off, on) in &pairs {
                    if offs.contains(&off) {
                        return Err("the same player is taken off twice".into());
                    }
                    if ons.contains(&on) || used.contains(&on) {
                        return Err("that player has already played".into());
                    }
                    let i = e.agents.iter().position(|a| a.team == team && a.on_pitch && a.player.id == off).ok_or("that player is not on the pitch")?;
                    let new = e.sheets[team].bench.iter().find(|p| p.id == on).cloned().ok_or("that player is not on the bench")?;
                    offs.push(off);
                    ons.push(on);
                    plan.push((i, new));
                }
                let mut lines = Vec::new();
                for (i, new) in plan {
                    let (name_off, name_on) = (e.agents[i].player.name.clone(), new.name.clone());
                    e.bring_on(i, new);
                    lines.push(format!("{name_on} replaces {name_off}."));
                }
                Ok(lines.join(" "))
            }
            MatchCommand::Instructions { instructions } => {
                e.sheets[team].instructions = instructions;
                Ok("The team instructions are changed.".into())
            }
            MatchCommand::Order { player, order } => {
                let i = e.agents.iter().position(|a| a.team == team && a.on_pitch && a.player.id == player).ok_or("that player is not on the pitch")?;
                let name = e.agents[i].player.name.clone();
                let minute = e.minute().0;
                let find_name = |agents: &[Agent], id: Id| -> String {
                    agents.iter().find(|a| a.player.id == id).map(|a| a.player.name.clone()).unwrap_or_else(|| "his man".into())
                };

                // Extreme dark-arts order: check discipline & temperament!
                // Disciplined or level-headed players refuse outright and may leak it after the match.
                if let crate::tactics::PlayerOrder::Reckless { target } = order {
                    let mp = &e.agents[i].player;
                    // Discipline and attributes run 1 to 100 (0 is unknown: average).
                    let disc = if mp.discipline == 0 { 50 } else { mp.discipline };
                    let refuses = disc >= 58 || (mp.attributes.aggression <= 35 && mp.attributes.composure >= 65);
                    self.scandal_orders.push(ScandalOrder { team: team as u8, player, target, minute, refused: refuses });
                    if refuses {
                        let tname = find_name(&e.agents, target);
                        e.agents[i].mood = (e.agents[i].mood - 0.25).clamp(-1.0, 1.0);
                        e.push_note(team, NoteKind::Tactical { text: format!("{name} shakes his head at the touchline — he refuses the reckless order!") });
                        return Ok(format!(
                            "{name} refused your reckless order: \"I'll play hard, gaffer, I'm not going out to injure {tname}.\""
                        ));
                    }
                }

                // Live flank swap for wide players.
                if order == crate::tactics::PlayerOrder::SwitchWings {
                    let cur_y = e.agents[i].slot.y;
                    if (cur_y - 0.5).abs() > 0.12 {
                        let mirror_y = 1.0 - cur_y;
                        let other = e.agents.iter().enumerate().find(|(j, a)| {
                            *j != i && a.team == team && a.on_pitch && (a.slot.y - mirror_y).abs() < 0.22 && (a.slot.x - e.agents[i].slot.x).abs() < 0.25
                        });
                        if let Some((j, _)) = other {
                            let sy = e.agents[j].slot.y;
                            let osy = e.agents[j].oop_slot.y;
                            e.agents[j].slot.y = cur_y;
                            e.agents[j].oop_slot.y = e.agents[i].oop_slot.y;
                            e.agents[i].slot.y = sy;
                            e.agents[i].oop_slot.y = osy;
                            let other_name = e.agents[j].player.name.clone();
                            self.orders.push(OrderMark { team: team as u8, player, order, minute });
                            return Ok(format!("{name} and {other_name} switch wings."));
                        } else {
                            e.agents[i].slot.y = mirror_y;
                            e.agents[i].oop_slot.y = 1.0 - e.agents[i].oop_slot.y;
                            self.orders.push(OrderMark { team: team as u8, player, order, minute });
                            return Ok(format!("{name} switches to the opposite flank."));
                        }
                    }
                }

                let mut plan = e.agents[i].plan.clone();
                let base = self.order_base.iter().find(|(t, id, _)| usize::from(*t) == team && *id == player).map(|x| x.2.clone());
                if order == crate::tactics::PlayerOrder::Clear {
                    let Some(base) = base else { return Ok(format!("{name} has had no orders in this match.")) };
                    plan.instructions = base;
                    self.order_base.retain(|(t, id, _)| !(usize::from(*t) == team && *id == player));
                } else {
                    if base.is_none() {
                        self.order_base.push((team as u8, player, plan.instructions.clone()));
                    }
                    order.apply(&mut plan.instructions);
                }
                let (pos, oop) = (e.agents[i].slot.position, e.agents[i].oop_slot.position);
                let plan = plan.valid_for_shape(pos, oop);
                e.agents[i].behaviour = behaviour_for(&e.agents[i].player, pos, oop, &plan);
                e.agents[i].plan = plan;
                self.orders.push(OrderMark { team: team as u8, player, order, minute });
                Ok(match order {
                    crate::tactics::PlayerOrder::ManMark { target } => format!("{name} is told to man-mark {}.", find_name(&e.agents, target)),
                    crate::tactics::PlayerOrder::CloseDown { target } => format!("{name} is told to close {} down.", find_name(&e.agents, target)),
                    crate::tactics::PlayerOrder::Provoke { target } => format!("{name} is told to wind up {} and draw a foul.", find_name(&e.agents, target)),
                    crate::tactics::PlayerOrder::RoughUp { target } => format!("{name} is told to rough up {} (high card risk).", find_name(&e.agents, target)),
                    crate::tactics::PlayerOrder::Reckless { target } => format!("{name} nods darkly — hunting {} (severe red-card & FA scandal risk!).", find_name(&e.agents, target)),
                    crate::tactics::PlayerOrder::Isolate { target } => format!("{name} is told to isolate and attack {} directly.", find_name(&e.agents, target)),
                    crate::tactics::PlayerOrder::DrawFouls => format!("{name} is looking for contact to draw fouls."),
                    crate::tactics::PlayerOrder::TimeWaste => format!("{name} is told to hold the ball and waste time."),
                    crate::tactics::PlayerOrder::Clear => format!("{name} goes back to his instructions."),
                    o => format!("{name}: \"{}\".", o.label()),
                })
            }
            MatchCommand::Plan { player, plan } => {
                let i = e.agents.iter().position(|a| a.team == team && a.on_pitch && a.player.id == player).ok_or("that player is not on the pitch")?;
                let (pos, oop) = (e.agents[i].slot.position, e.agents[i].oop_slot.position);
                let plan = plan.valid_for_shape(pos, oop);
                e.agents[i].behaviour = behaviour_for(&e.agents[i].player, pos, oop, &plan);
                e.agents[i].plan = plan;
                Ok(format!("{} has new instructions.", e.agents[i].player.name))
            }
            MatchCommand::Formation { formation, assignment, plans, shape, oop_formation, oop_shape } => {
                if !crate::tactics::FORMATIONS.contains(&formation.as_str()) {
                    return Err("unknown formation".into());
                }
                let t = crate::tactics::Tactic { shape, oop_formation, oop_shape, plans, ..crate::tactics::Tactic::new(&formation, Default::default()) };
                let t = t.validated()?;
                let (slots, oop) = (t.slots(), t.oop_slots());
                for (k, id) in assignment.iter().enumerate().take(slots.len()) {
                    let Some(id) = id else { continue };
                    if let Some(i) = e.agents.iter().position(|a| a.team == team && a.on_pitch && a.player.id == *id) {
                        e.agents[i].slot = slots[k];
                        e.agents[i].oop_slot = oop[k];
                        e.agents[i].k = k;
                        e.agents[i].behaviour = behaviour_for(&e.agents[i].player, slots[k].position, oop[k].position, &t.plans[k]);
                        e.agents[i].plan = t.plans[k].clone();
                    }
                }
                let sheet = &mut e.sheets[team];
                sheet.formation = t.formation.clone();
                sheet.oop_slots = oop;
                sheet.slots = slots;
                let name = match &t.oop_formation {
                    Some(o) if *o != t.formation => format!("{} ({o} without the ball)", t.formation),
                    _ => t.formation.clone(),
                };
                Ok(format!("The team switches to {name}."))
            }
            MatchCommand::Opposition { opposition } => {
                e.sheets[team].opposition = opposition;
                Ok("The opposition instructions are changed.".into())
            }
            MatchCommand::SetPieces { set_pieces } => {
                let mut sp = set_pieces;
                let mut t = crate::tactics::Tactic::new("4-4-2", Default::default());
                t.set_pieces = std::mem::take(&mut sp);
                e.sheets[team].set_pieces = t.validated()?.set_pieces;
                Ok("The set-piece routines are changed.".into())
            }
            MatchCommand::Takers { takers } => {
                e.sheets[team].takers = takers;
                Ok("Set-piece takers are updated.".into())
            }
            MatchCommand::Shout { shout, team_talk } => {
                let line = e.shout(team, shout, team_talk);
                self.shouts.push(ShoutMark { team: team as u8, shout, frame, player: None, team_talk });
                Ok(line)
            }
            MatchCommand::Talk { player, shout } => {
                let i = e.agents.iter().position(|a| a.team == team && a.on_pitch && a.player.id == player).ok_or("that player is not on the pitch")?;
                let line = e.talk(i, shout);
                self.shouts.push(ShoutMark { team: team as u8, shout, frame, player: Some(player), team_talk: false });
                Ok(line)
            }
            MatchCommand::WarmUp { player, on } => {
                let name = e.free_sub(team, player)?;
                let clock = e.clock;
                let p = e.prep_mut(team, player);
                if on {
                    if p.warm_from.is_some() {
                        return Ok(format!("{name} is already warming up."));
                    }
                    p.warm_from = Some(clock);
                    Ok(format!("{name} starts warming up."))
                } else {
                    p.warm_from = None;
                    Ok(format!("{name} sits back down."))
                }
            }
            MatchCommand::Brief { player, shout, lift } => {
                let name = e.free_sub(team, player)?;
                let p = e.prep_mut(team, player);
                if p.briefed.is_some() {
                    return Err(format!("you have already had a word with {name}"));
                }
                p.briefed = Some(shout);
                p.lift = (p.lift + lift.clamp(-0.5, 0.6)).clamp(-0.6, 0.7);
                Ok(if lift >= 0.25 {
                    format!("{name} is itching to get on.")
                } else if lift > 0.0 {
                    format!("{name} nods and gets ready.")
                } else {
                    format!("{name} does not look happy about it.")
                })
            }
            MatchCommand::Grate { player } => match player {
                None => {
                    e.mood[team] = (e.mood[team] - 0.08).clamp(-1.0, 1.0);
                    Ok("The players have stopped listening; it starts to grate.".into())
                }
                Some(id) => {
                    if let Some(i) = e.agents.iter().position(|a| a.team == team && a.on_pitch && a.player.id == id) {
                        e.agents[i].mood = (e.agents[i].mood - 0.15).clamp(-1.0, 1.0);
                        Ok(format!("{} has heard enough.", e.agents[i].player.name))
                    } else {
                        let name = e.free_sub(team, id)?;
                        let p = e.prep_mut(team, id);
                        p.lift = (p.lift - 0.1).max(-0.6);
                        Ok(format!("{name} has heard enough."))
                    }
                }
            },
            MatchCommand::Rally { shout, power } => {
                let line = e.shout_scaled(team, shout, true, power.clamp(0.0, 1.0));
                self.shouts.push(ShoutMark { team: team as u8, shout, frame, player: None, team_talk: true });
                Ok(line)
            }
            MatchCommand::Verdict { tone, team_talk, mood, fire, focus, players } => {
                let line = e.verdict(team, tone, team_talk, [mood, fire, focus], &players);
                self.shouts.push(ShoutMark {
                    team: team as u8,
                    shout: tone,
                    frame,
                    player: (players.len() == 1 && mood == 0.0).then(|| players[0].0),
                    team_talk,
                });
                Ok(line)
            }
            MatchCommand::Nudge { mood, fire, focus } => {
                let c = |x: f32| if x.is_finite() { x.clamp(-0.5, 0.5) } else { 0.0 };
                e.mood[team] = (e.mood[team] + c(mood)).clamp(-1.0, 1.0);
                e.fire[team] = (e.fire[team] + c(fire)).clamp(-1.0, 1.0);
                e.focus[team] = (e.focus[team] + c(focus)).clamp(0.0, 1.0);
                Ok(String::new())
            }
            MatchCommand::Preset { preset } => {
                preset.apply(&mut e.sheets[team].instructions);
                Ok(format!("{}: the team adjusts.", preset.label()))
            }
            MatchCommand::Revert => {
                e.sheets[team].instructions = e.start_instr[team].clone();
                for k in 0..e.plan_active[team].len() {
                    e.plan_active[team][k] = false;
                    e.plan_saved[team][k] = None;
                }
                Ok("The team goes back to the instructions it started with.".into())
            }
            MatchCommand::MatchPlan { plan } => {
                let mut t = crate::tactics::Tactic::new("4-4-2", Default::default());
                t.match_plan = plan;
                let mut plan = t.validated()?.match_plan;
                plan.touchline = e.sheets[team].match_plan.touchline.clone();
                let (r, s) = (plan.rules.len(), plan.subs.len());
                e.plan_active[team] = vec![false; r];
                e.plan_fired[team] = vec![false; r];
                e.plan_saved[team] = vec![None; r];
                e.plan_subs_done[team] = vec![false; s];
                e.sheets[team].match_plan = plan;
                Ok("The match plan is updated.".into())
            }
            MatchCommand::Delegate { on } => {
                if !self.human[team] {
                    return Err("this side is not yours".into());
                }
                e.manual[team] = !on;
                e.sheets[team].match_plan.delegate = on;
                Ok(if on { "Your assistant takes charge of the touchline.".into() } else { "You take charge of the touchline again.".into() })
            }
            MatchCommand::Bench { subs, shouts, talks } => {
                if !self.human[team] {
                    return Err("this side is not yours".into());
                }
                let t = e.sheets[team].match_plan.touchline.get_or_insert_with(|| crate::tactics::Touchline {
                    who: "Your assistant".into(),
                    skill: 50,
                    from_minute: 60,
                    tired_below: 75,
                    max_subs: MAX_SUBS(),
                    keep_one: true,
                    ..Default::default()
                });
                let mut said = Vec::new();
                if let Some(on) = subs {
                    t.subs = on;
                    said.push(if on { "makes the substitutions" } else { "leaves the substitutions to you" });
                }
                if let Some(on) = shouts {
                    t.shouts = on;
                    said.push(if on { "shouts from the touchline" } else { "stops shouting" });
                }
                if let Some(on) = talks {
                    t.talks = on;
                    said.push(if on { "gives the half-time talk" } else { "leaves the half-time talk to you" });
                }
                Ok(format!("{} {}.", t.who, said.join(" and ")))
            }
        }
    }

    /// Plays the rest of the match and returns the result.
    pub fn finish(mut self) -> MatchOutcome {
        while !self.finished {
            self.advance(600.0);
        }
        self.e.finish()
    }
}

impl Engine {
    /// The assistant replaces injured players the manager has not dealt with
    /// once the treatment time is up.
    fn resolve_pending(&mut self) {
        for team in 0..2 {
            if self.pending_keeper[team].is_some_and(|t| t <= self.clock) || (self.step.is_multiple_of(HZ) && self.pending_keeper[team].is_none() && self.keeper(team).is_none()) {
                self.ensure_keeper(team);
            }
        }
        if self.pending_injury.is_empty() {
            return;
        }
        let now = self.clock;
        let due: Vec<usize> = self.pending_injury.iter().filter(|(_, t)| *t <= now).map(|(i, _)| *i).collect();
        self.pending_injury.retain(|(_, t)| *t > now);
        for i in due {
            if self.agents[i].on_pitch && self.agents[i].stats.injury_days.is_some() {
                self.substitute(i);
            }
        }
    }

    /// A word with one player. How it lands depends on how they are playing
    /// and how composed they are.
    fn talk(&mut self, i: usize, shout: Shout) -> String {
        let r = match_rating(&self.agents[i], self.goals);
        let calm = f32::from(self.agents[i].player.attributes.composure) / 100.0;
        let booked = self.agents[i].yellow > 0;
        let name = self.agents[i].player.name.clone();
        let (delta, line) = match shout {
            Shout::Praise if r >= one_to_one::GOOD_RATING() => (one_to_one::PRAISE_PLAYING_WELL(), format!("{name} is delighted with the praise.")),
            Shout::Praise if r >= one_to_one::OK_RATING() => (one_to_one::PRAISE_OK(), format!("{name} appreciates it.")),
            Shout::Praise => (one_to_one::PRAISE_PLAYING_BADLY(), format!("{name} looks puzzled; they know they have not played well.")),
            Shout::Encourage if r < one_to_one::STRUGGLING_RATING() => (one_to_one::ENCOURAGE_STRUGGLING(), format!("{name} takes heart.")),
            Shout::Encourage => (one_to_one::ENCOURAGE(), format!("{name} nods.")),
            Shout::DemandMore if r < one_to_one::POOR_RATING() && calm >= one_to_one::CALM_ENOUGH() => {
                (one_to_one::DEMAND_STINGS(), format!("{name} is stung and wants to prove you wrong."))
            }
            Shout::DemandMore if r < one_to_one::POOR_RATING() => (one_to_one::DEMAND_RATTLES(), format!("{name} looks rattled.")),
            Shout::DemandMore if r < one_to_one::GOOD_RATING() => (one_to_one::DEMAND_OK(), format!("{name} promises more.")),
            Shout::DemandMore => (one_to_one::DEMAND_UNFAIR(), format!("{name} thinks that is unfair.")),
            Shout::Rage if r < one_to_one::POOR_RATING() && calm >= one_to_one::CALM_ENOUGH() => {
                (one_to_one::RAGE_STINGS(), format!("{name} glares back, then gets on with it."))
            }
            Shout::Rage => (one_to_one::RAGE(), format!("{name} is shaken by the abuse.")),
            Shout::FireUp if calm < one_to_one::HOTHEAD_COMPOSURE() && booked => {
                (one_to_one::FIRE_UP_BOOKED(), format!("{name} is wound up, and already on a booking."))
            }
            Shout::FireUp => (one_to_one::FIRE_UP(), format!("{name} is fired up.")),
            Shout::CalmDown if booked => (one_to_one::CALM_BOOKED(), format!("{name} promises to keep their head.")),
            Shout::CalmDown => (one_to_one::CALM(), format!("{name} was calm already.")),
            Shout::Focus if r < one_to_one::STRUGGLING_RATING() => (one_to_one::FOCUS_STRUGGLING(), format!("{name} sharpens up.")),
            Shout::Focus => (one_to_one::FOCUS(), format!("{name} nods.")),
        };
        self.agents[i].mood = (self.agents[i].mood + delta).clamp(-1.0, 1.0);
        self.pds_word(i, shout, delta);
        line
    }

    /// How much of a shout lands right now. A shout has full effect once the
    /// last one is `SHOUT_GAP` seconds old, or straight away after a goal or a
    /// sending-off. Shouting again sooner gets a fraction of the effect.
    pub fn shout_power(&self, team: usize) -> f32 {
        if self.clock - self.last_shout[team] >= SHOUT_GAP() || self.clock - self.last_big <= SHOUT_BIG_WINDOW() {
            1.0
        } else {
            SHOUT_REPEAT_POWER()
        }
    }

    /// Applies an AI-led talk's capped verdict. `[mood, fire, focus]` for
    /// the team and a mood change per player, all -1..+1.
    fn verdict(&mut self, team: usize, tone: Shout, talk: bool, team_change: [f32; 3], players: &[(Id, f32)]) -> String {
        let power = if talk { 1.0 } else { self.shout_power(team) };
        let scale = power * self.sheets[team].pds.talk_power.clamp(0.5, 1.5);
        self.last_shout[team] = self.clock;
        let [mood, fire, focus] = team_change.map(|x| x.clamp(-1.0, 1.0) * scale);
        self.mood[team] = (self.mood[team] + mood).clamp(-1.0, 1.0);
        self.fire[team] = (self.fire[team] + fire).clamp(-1.0, 1.0);
        self.focus[team] = (self.focus[team] + focus).clamp(0.0, 1.0);
        if mood != 0.0 {
            self.pds_talk(team, mood, talk);
        }
        for &(id, d) in players {
            let d = d.clamp(-1.0, 1.0) * scale;
            if let Some(i) = self.agents.iter().position(|a| a.team == team && a.on_pitch && a.player.id == id) {
                self.agents[i].mood = (self.agents[i].mood + d).clamp(-1.0, 1.0);
                self.pds_word(i, tone, d);
            } else if self.free_sub(team, id).is_ok() {
                let p = self.prep_mut(team, id);
                p.lift = (p.lift + d).clamp(-0.6, 0.7);
            }
        }
        let total = mood + fire.abs() * 0.3 + focus.abs() * 0.3 + players.iter().map(|p| p.1 * scale).sum::<f32>() / 4.0;
        let line = if mood <= -0.15 || total < -0.1 {
            "It goes down badly; some of the players look unhappy."
        } else if total >= 0.5 {
            "It hits home; the players are right with you."
        } else if total >= 0.15 {
            "The players take it on board."
        } else {
            "The players listen; it changes little."
        };
        if power < 1.0 {
            return format!("{line} They have heard it before, so it lands only in part.");
        }
        line.to_string()
    }

    /// The players' response to a shout depends on the score and the clock.
    fn shout(&mut self, team: usize, shout: Shout, talk: bool) -> String {
        self.shout_scaled(team, shout, talk, 1.0)
    }

    /// A shout whose effect is scaled by `weight` (someone else's speech).
    fn shout_scaled(&mut self, team: usize, shout: Shout, talk: bool, weight: f32) -> String {
        let power = (if talk { 1.0 } else { self.shout_power(team) }) * weight;
        let diff = i32::from(self.goals[team]) - i32::from(self.goals[1 - team]);
        let late = self.clock > shouts::LATE_MINUTE() * 60.0;
        let scale = (if talk { shouts::TEAM_TALK_WEIGHT() } else { 1.0 }) * power * self.sheets[team].pds.talk_power.clamp(0.5, 1.5);
        self.last_shout[team] = self.clock;
        let (mood, fire, focus, line) = match shout {
            Shout::Encourage if diff <= 0 => (shouts::ENCOURAGE_NOT_AHEAD(), 0.0, 0.0, "The players lift themselves."),
            Shout::Encourage => (shouts::ENCOURAGE_AHEAD(), 0.0, 0.0, "The players nod along."),
            Shout::Praise if diff >= 0 => (shouts::PRAISE_NOT_BEHIND(), 0.0, 0.0, "The players are buoyed by the praise."),
            Shout::Praise => (shouts::PRAISE_BEHIND(), 0.0, 0.0, "The praise rings hollow; some players look complacent."),
            Shout::DemandMore if diff < 0 => (shouts::DEMAND_BEHIND().0, shouts::DEMAND_BEHIND().1, 0.0, "The players respond and raise their game."),
            Shout::DemandMore if diff == 0 => (shouts::DEMAND_LEVEL().0, shouts::DEMAND_LEVEL().1, 0.0, "The players try to step it up."),
            Shout::DemandMore => (shouts::DEMAND_AHEAD(), 0.0, 0.0, "The players feel that is unfair and look frustrated."),
            Shout::Rage if diff < 0 => (shouts::RAGE_BEHIND().0, shouts::RAGE_BEHIND().1, shouts::RAGE_FOCUS(), "The players are jolted, but some look rattled."),
            Shout::Rage => (shouts::RAGE_NOT_BEHIND().0, shouts::RAGE_NOT_BEHIND().1, shouts::RAGE_FOCUS(), "The outburst shocks the players. Heads drop."),
            Shout::FireUp => (shouts::FIRE_UP().0, shouts::FIRE_UP().1, 0.0, "The players fly into challenges."),
            Shout::CalmDown => {
                let cards = self.stats[team].yellow + self.stats[team].red;
                (if cards >= 2 { shouts::CALM_CARDS() } else { shouts::CALM() }, shouts::CALM_FIRE(), shouts::CALM_FOCUS(), "The players settle down.")
            }
            Shout::Focus if late && diff > 0 => {
                (shouts::FOCUS_LATE_LEAD().0, 0.0, shouts::FOCUS_LATE_LEAD().1, "The players concentrate on seeing the game out.")
            }
            Shout::Focus => (shouts::FOCUS().0, 0.0, shouts::FOCUS().1, "The players sharpen up."),
        };
        self.mood[team] = (self.mood[team] + mood * scale).clamp(-1.0, 1.0);
        self.fire[team] = (self.fire[team] + fire * scale).clamp(-1.0, 1.0);
        self.focus[team] = (self.focus[team] + focus * scale).clamp(0.0, 1.0);
        if weight >= 1.0 || talk {
            self.pds_talk(team, mood * scale, talk);
        }
        if weight < 1.0 {
            return line.to_string();
        }
        if power < 1.0 {
            return format!("{line} They have heard it before, so it lands only in part.");
        }
        line.to_string()
    }
}

/// A player's match rating so far, on the familiar 3 to 10 scale.
fn match_rating(a: &Agent, goals: [u8; 2]) -> f32 {
    let mut rating = a.stats.rating;
    let (gf, ga) = (goals[a.team], goals[1 - a.team]);
    rating += match gf.cmp(&ga) {
        std::cmp::Ordering::Greater => 0.3,
        std::cmp::Ordering::Less => -0.3,
        std::cmp::Ordering::Equal => 0.0,
    };
    if ga == 0 && matches!(a.slot.position, GK | CB | LB | RB) {
        rating += 0.4;
    }
    // Bring the raw score onto the familiar scale: about 6.8 for an
    // ordinary game, 8 and up for a standout one.
    6.8 + (rating - RATING_MID()) * RATING_SPREAD()
}

fn sub_fit(p: &MatchPlayer, pos: Position) -> f32 {
    let base = f32::from(crate::worldgen::ability_for(pos, &p.attributes));
    let familiar = if p.natural_position == pos { 0.0 } else { 6.0 };
    (base - familiar) * (0.5 + 0.5 * p.condition)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Attributes;
    use crate::tactics::{formation_slots, Instructions};

    fn sheet(id: Id) -> TeamSheet {
        let slots = formation_slots("4-4-2");
        let starters = slots
            .iter()
            .enumerate()
            .map(|(i, s)| MatchPlayer {
                id: id * 100 + i as Id,
                name: format!("P{i}"),
                number: i as u8 + 1,
                natural_position: s.position,
                ability: 0,
                attributes: Attributes::from_values(&vec![60; Attributes::NAMES.len()]),
                condition: 1.0,
                injury_proneness: 30,
                height_cm: 182,
                left_foot: 40,
                right_foot: 80,
                discipline: 0,
                traits: Vec::new(),
                pds: Default::default(),
                sub_reluctant: false,
                imprints: Vec::new(),
            })
            .collect();
        TeamSheet {
            club_id: id,
            name: format!("T{id}"),
            short_name: format!("T{id}"),
            kit_primary: "#fff".into(),
            kit_secondary: "#000".into(),
            kit: Default::default(),
            formation: "4-4-2".into(),
            instructions: Instructions::balanced(),
            slots,
            starters,
            bench: vec![],
            plans: vec![],
            position_plans: vec![],
            personalized: vec![],
            takers: Default::default(),
            oop_slots: vec![],
            set_pieces: Default::default(),
            opposition: vec![],
            match_plan: Default::default(),
            drill: Default::default(),
            pds: Default::default(),
            ai: Default::default(),
            refused_orders: vec![],
            manager_name: None,
            captain_id: None,
            changes_in: vec![],
            changes_out: vec![],
        }
    }

    #[test]
    fn shape_is_mirror_symmetric() {
        let (a, b) = (sheet(1), sheet(2));
        let cond = MatchConditions {
            pitch_length: 105.0,
            pitch_width: 68.0,
            weather: Weather::Clear,
            home_advantage: false,
            referee_strictness: 50,
            referee: Default::default(),
            pitch: crate::matchsim::NEUTRAL_PITCH,
            temperature: 14,
            knockout: false,
            seed: 1,
            aggregate: [0, 0],
        };
        let mut e = Engine::new(a.clone(), b.clone(), cond.clone(), false);
        // Put every player at their mirrored shape position and the ball at a
        // point, then compare the targets each side wants.
        e.reset_shape();
        e.ball = Ball::Free;
        for (bx, by) in [(52.5, 34.0), (30.0, 20.0), (80.0, 50.0)] {
            e.bx = bx;
            e.by = by;
            e.possession_team = 0;
            let t0: Vec<(f32, f32)> = (0..11).map(|i| e.shape_target(i, true)).chain((0..11).map(|i| e.shape_target(i, false))).collect();
            // Mirror the ball and give the other side possession.
            e.bx = 105.0 - bx;
            e.by = 68.0 - by;
            e.possession_team = 1;
            let t1: Vec<(f32, f32)> = (11..22).map(|i| e.shape_target(i, true)).chain((11..22).map(|i| e.shape_target(i, false))).collect();
            for k in 0..22 {
                assert!((t0[k].0 - (105.0 - t1[k].0)).abs() < 0.5, "x slot {k} ball {bx},{by}: {:?} vs {:?}", t0[k], t1[k]);
                assert!((t0[k].1 - (68.0 - t1[k].1)).abs() < 0.5, "y slot {k}: {:?} vs {:?}", t0[k], t1[k]);
            }
        }
    }

    pub(super) fn conditions(seed: u64) -> MatchConditions {
        MatchConditions {
            pitch_length: 105.0,
            pitch_width: 68.0,
            weather: Weather::Clear,
            home_advantage: true,
            referee_strictness: 50,
            referee: Default::default(),
            pitch: crate::matchsim::NEUTRAL_PITCH,
            temperature: 14,
            knockout: false,
            seed,
            aggregate: [0, 0],
        }
    }

    pub(super) fn with_bench(id: Id) -> TeamSheet {
        let mut s = sheet(id);
        s.bench = s.starters.iter().take(5).map(|p| MatchPlayer { id: p.id + 50, name: format!("B{}", p.number), ..p.clone() }).collect();
        s
    }

    #[test]
    fn live_match_without_changes_matches_simulate() {
        for seed in [3, 11] {
            let (a, b) = (with_bench(1), with_bench(2));
            let whole = simulate(&a, &b, &conditions(seed));
            let mut live = LiveMatch::new(a, b, conditions(seed), [false, false]);
            let mut frames = Vec::new();
            let mut fine = Vec::new();
            let mut states = Vec::new();
            let mut scans = Vec::new();
            let mut motion = Vec::new();
            let mut condition = Vec::new();
            let mut moves = Vec::new();
            let mut breaks = 0;
            while !live.finished() {
                let chunk = live.advance(37.3);
                assert_eq!(chunk.first_frame as usize * live.frame_len(), frames.len());
                assert_eq!(chunk.motion.len(), chunk.ball_state.len() * MOTION_STRIDE);
                assert_eq!(chunk.frames.len(), chunk.ball_state.len() * live.frame_len());
                assert_eq!(chunk.fine.len(), chunk.ball_state.len() * FINE_STRIDE);
                fine.extend(chunk.fine);
                states.extend(chunk.ball_state);
                motion.extend(chunk.motion);
                condition.extend(chunk.condition);
                assert_eq!(condition.len(), presentation::condition_bytes(states.len()));
                moves.extend(chunk.moves);
                scans.extend(chunk.scans);
                frames.extend(chunk.frames);
                breaks += usize::from(chunk.at_break);
            }
            assert_eq!(breaks, 1, "half-time pause");
            let out = live.finish();
            assert_eq!(out.home_goals, whole.home_goals);
            assert_eq!(out.events, whole.events);
            assert_eq!(out.players, whole.players);
            let replay = out.replay.unwrap();
            assert_eq!(replay.frames, frames);
            assert_eq!(replay.fine, fine);
            assert_eq!(whole.replay.as_ref().unwrap().fine, fine);
            assert!(moves.iter().any(|m| m.early_ms.is_some_and(|v| v > 0 && v < 100)));
            for (base, sub) in frames.chunks_exact(47).zip(fine.chunks_exact(FINE_STRIDE)) {
                for (&dm, &cm) in base.iter().zip(&sub[94..]) {
                    assert!(dm == -1 && cm == -1 || (dm * 10 - cm).abs() <= 5);
                }
            }
            assert_eq!(replay.ball_state, states);
            assert_eq!(replay.motion, motion);
            assert_eq!(replay.condition, condition);
            assert!(condition.chunks_exact(2).all(|c| c[0] <= 100 && c[1] & 127 <= 100));
            assert!(condition.chunks_exact(2).any(|c| c[0] < 99 && c[1] < 90));
            assert!(moves.iter().filter(|m| m.left.is_some() || m.kind == MoveKind::KeeperTouch).all(|m| m.contact.is_some()));
            assert_eq!(replay.moves, moves);
            assert!(!scans.is_empty());
            assert_eq!(replay.scans, scans);
            assert!(states.iter().all(|s| match s & 3 {
                0 => (1..=22).contains(&(s >> 3)) && ((s >> 3) - 1) / 11 == ((s >> 2) & 1),
                _ => s >> 3 == 0,
            }));
            assert!(moves.iter().any(|m| m.left.is_some()));
            assert!(moves.windows(2).all(|w| w[0].frame <= w[1].frame));
            assert_eq!(whole.replay.as_ref().unwrap(), &replay);
        }
    }

    #[test]
    fn live_commands_take_effect() {
        let (a, b) = (with_bench(1), with_bench(2));
        let mut live = LiveMatch::new(a.clone(), b, conditions(5), [true, false]);
        live.advance(600.0);
        let off = a.starters[9].id;
        let on = a.bench[0].id;
        live.command(0, MatchCommand::Substitute { off, on }).unwrap();
        assert!(live.command(0, MatchCommand::Substitute { off, on }).is_err(), "cannot repeat");
        let snap = live.snapshot();
        assert!(snap.players.iter().any(|p| p.id == on && p.on_pitch));
        assert_eq!(snap.subs_used[0], 1);
        let mut instr = Instructions::balanced();
        instr.mentality = 90;
        live.command(0, MatchCommand::Instructions { instructions: instr }).unwrap();
        assert_eq!(live.snapshot().instructions[0].mentality, 90);
        let plan = SlotPlan::new(crate::tactics::Role::Poacher, Some(crate::tactics::Role::TrackingForward));
        live.command(0, MatchCommand::Plan { player: a.starters[10].id, plan }).unwrap();
        let ids: Vec<Option<Id>> = live.snapshot().players.iter().filter(|p| p.team == 0 && p.on_pitch).map(|p| Some(p.id)).collect();
        live.command(
            0,
            MatchCommand::Formation {
                formation: "4-3-3".into(),
                assignment: ids,
                plans: vec![],
                shape: vec![],
                oop_formation: Some("4-1-4-1".into()),
                oop_shape: vec![],
            },
        )
        .unwrap();
        assert_eq!(live.snapshot().formation[0], "4-3-3");
        let snap = live.snapshot();
        assert!(snap.players.iter().filter(|p| p.team == 0 && p.on_pitch).any(|p| p.ip_slot != p.oop_slot), "a separate shape without the ball");
        let reply = live.command(0, MatchCommand::Shout { shout: Shout::Encourage, team_talk: false }).unwrap();
        assert!(!reply.is_empty());
        assert!(live.snapshot().mood[0] != 0.0);
        let out = live.finish();
        assert!(out.events.iter().any(|e| matches!(e.kind, EventKind::Substitution { on: x, .. } if x == on)));
        // A manual side makes no fatigue substitutions of its own.
        let subs = out.events.iter().filter(|e| e.team == 0 && matches!(e.kind, EventKind::Substitution { .. })).count();
        let injuries = out.events.iter().filter(|e| e.team == 0 && matches!(e.kind, EventKind::Injury { .. })).count();
        assert!(subs <= 1 + injuries);
    }

    #[test]
    fn orders_to_one_player_change_his_play() {
        let (a, b) = (with_bench(1), sheet(2));
        let target = b.starters[9].id;
        let mut live = LiveMatch::new(a.clone(), b.clone(), conditions(3), [true, false]);
        live.advance(60.0);
        let me = a.starters[6].id;
        let line = live.command(0, MatchCommand::Order { player: me, order: crate::tactics::PlayerOrder::ManMark { target } }).unwrap();
        assert!(line.contains("man-mark"), "{line}");
        let snap = live.snapshot();
        let p = snap.players.iter().find(|p| p.id == me).unwrap();
        assert_eq!(p.instructions.mark_player, Some(target));
        assert_eq!(snap.orders.len(), 1);
        live.command(0, MatchCommand::Order { player: me, order: crate::tactics::PlayerOrder::ShootOnSight }).unwrap();
        assert_eq!(live.snapshot().players.iter().find(|p| p.id == me).unwrap().instructions.shooting, 1);
        // Clearing goes back to what he had before the first order.
        live.command(0, MatchCommand::Order { player: me, order: crate::tactics::PlayerOrder::Clear }).unwrap();
        let p = live.snapshot().players.into_iter().find(|p| p.id == me).unwrap();
        assert_eq!((p.instructions.mark_player, p.instructions.shooting), (None, 0));
        // The match plays differently with an order than without.
        let fp = |orders: bool| {
            let mut l = LiveMatch::new(a.clone(), b.clone(), conditions(5), [true, false]);
            l.advance(30.0);
            if orders {
                l.command(0, MatchCommand::Order { player: a.starters[9].id, order: crate::tactics::PlayerOrder::ShootOnSight }).unwrap();
                l.command(0, MatchCommand::Order { player: a.starters[2].id, order: crate::tactics::PlayerOrder::ManMark { target } }).unwrap();
            }
            while !l.finished() {
                l.advance(600.0);
            }
            let o = l.finish();
            (o.stats[0].shots, o.stats[0].passes, o.stats[1].passes)
        };
        assert_ne!(fp(true), fp(false));
    }

    #[test]
    fn several_substitutions_at_once() {
        let (a, b) = (with_bench(1), with_bench(2));
        let mut live = LiveMatch::new(a.clone(), b, conditions(9), [true, false]);
        live.advance(600.0);
        let (off1, off2) = (a.starters[8].id, a.starters[9].id);
        let (on1, on2) = (a.bench[0].id, a.bench[1].id);
        // A bad pair leaves the team as it was.
        assert!(live.command(0, MatchCommand::Substitutions { pairs: vec![(off1, on1), (off2, a.starters[0].id)] }).is_err());
        assert_eq!(live.snapshot().subs_used[0], 0);
        live.command(0, MatchCommand::Substitutions { pairs: vec![(off1, on1), (off2, on2)] }).unwrap();
        let snap = live.snapshot();
        assert_eq!(snap.subs_used[0], 2);
        assert!(snap.players.iter().any(|p| p.id == on1 && p.on_pitch));
        assert!(snap.players.iter().any(|p| p.id == on2 && p.on_pitch));
        assert!(
            live.command(0, MatchCommand::Substitutions { pairs: vec![(a.starters[7].id, a.bench[2].id); 4] }).is_err(),
            "only three left, and one player twice"
        );
    }

    #[test]
    fn repeat_shouts_land_in_part() {
        let (a, b) = (with_bench(1), with_bench(2));
        let mut live = LiveMatch::new(a, b, conditions(4), [true, false]);
        live.advance(300.0);
        // Straight after a goal any shout lands in full, so wait for a quiet spell.
        while live.e.clock - live.e.last_big <= SHOUT_BIG_WINDOW() {
            live.advance(30.0);
        }
        let first = live.command(0, MatchCommand::Shout { shout: Shout::Encourage, team_talk: false }).unwrap();
        assert!(!first.contains("heard it before"));
        assert!(live.snapshot().shout_ready_in[0] > 800.0);
        assert!(live.snapshot().shout_power[0] < 1.0);
        live.advance(60.0);
        let again = live.command(0, MatchCommand::Shout { shout: Shout::Encourage, team_talk: false }).unwrap();
        assert!(again.contains("heard it before"));
        // Fifteen minutes later it is back to full effect.
        live.advance(16.0 * 60.0);
        let later = live.command(0, MatchCommand::Shout { shout: Shout::Encourage, team_talk: false }).unwrap();
        assert!(!later.contains("heard it before"));
    }

    #[test]
    fn live_injury_waits_for_the_manager_then_the_assistant() {
        let mut seen = false;
        for seed in 1..40 {
            let mut a = with_bench(1);
            for p in &mut a.starters {
                p.injury_proneness = 100;
            }
            let mut live = LiveMatch::new(a, with_bench(2), conditions(seed), [true, false]);
            while !live.finished() {
                let chunk = live.advance(60.0);
                let Some(inc) = chunk.incident else { continue };
                if inc.kind != IncidentKind::Injury || inc.team != 0 {
                    continue;
                }
                let on = |l: &LiveMatch| l.snapshot().players.iter().any(|p| p.id == inc.player && p.on_pitch);
                assert!(on(&live), "the injured player waits for the manager");
                let subs = live.snapshot().subs_used[0];
                if subs >= MAX_SUBS() {
                    continue;
                }
                // A break or another stoppage can end a chunk early.
                for _ in 0..5 {
                    if !on(&live) || live.finished() {
                        break;
                    }
                    live.advance(INJURY_GRACE() + 1.0);
                }
                assert!(!on(&live), "the assistant replaces them after the grace time");
                assert!(live.snapshot().subs_used[0] > subs);
                seen = true;
                break;
            }
            if seen {
                break;
            }
        }
        assert!(seen, "no injury on the managed side in any seed");
    }

    #[test]
    fn in_your_own_box_setting_changes_how_often_teams_clear() {
        // Not balancing: proof that the setting reaches the pitch.
        let run = |own_box: OwnBox| {
            let (mut a, b) = (sheet(1), sheet(2));
            a.instructions.advanced.own_box = own_box;
            let mut clears = 0;
            for seed in 0..6 {
                let o = simulate_with(&a, &b, &conditions(seed), true);
                let an = o.analysis.expect("recorded");
                clears += an.actions.iter().filter(|x| x.team == 0 && x.kind == crate::matchsim::analysis::ActionKind::Clearance).count();
            }
            clears
        };
        let (out, clear) = (run(OwnBox::PlayOut), run(OwnBox::Clear));
        assert!(clear > out, "clear it {clear} v play it out {out}");
    }

    #[test]
    fn scorers_celebrate_and_team_mates_join_them() {
        let mut seen = 0;
        for seed in [3, 7, 11, 19] {
            if seen >= 3 {
                break;
            }
            let mut e = Engine::new(sheet(1), sheet(2), conditions(seed), false);
            e.mark_period();
            let mut goals = 0;
            while seen < 3 {
                e.tick();
                if e.goals[0] + e.goals[1] > goals {
                    goals = e.goals[0] + e.goals[1];
                    if let Some(c) = e.celebration {
                        let start = e.pos(c.scorer);
                        let near: Vec<usize> = e.on_pitch(c.team).into_iter().filter(|&i| i != c.scorer && e.agents[i].slot.position != GK && dist(e.pos(i), start) < 25.0).collect();
                        // Measured to where he is going: a team-mate who has just
                        // emptied his legs on a run into the box jogs over and can
                        // trail a scorer still sprinting off to the corner flag.
                        let gap_before: f32 = near.iter().map(|&i| dist(e.pos(i), c.spot)).sum();
                        for _ in 0..(6 * HZ) {
                            e.tick();
                        }
                        // He has covered most of the way to his spot (a long run off
                        // to the corner flag takes more than six seconds).
                        let left = dist(e.pos(c.scorer), c.spot);
                        assert!(left < 2.5 || left < 0.25 * dist(start, c.spot), "the scorer runs off to his spot: {:?} -> {:?}, at {:?}", start, c.spot, e.pos(c.scorer));
                        let gap_after: f32 = near.iter().map(|&i| dist(e.pos(i), c.spot)).sum();
                        assert!(near.is_empty() || gap_after < gap_before, "team-mates go to him");
                        seen += 1;
                    }
                }
                if e.time_up() && !e.end_period() {
                    break;
                }
            }
        }
        assert!(seen > 0, "some goal was celebrated");
    }

    #[test]
    fn players_dive_to_head_low_balls_near_goal() {
        // Attackers throw themselves at low balls across goal and defenders
        // at ones across their own: now and then, never all the time. An
        // attacker does it about once in five matches, so it takes a few.
        let (mut attacking, mut defending, mut matches) = (0, 0, 0);
        for seed in 1..=24 {
            let mut e = Engine::new(sheet(1), sheet(2), conditions(seed), false);
            e.keep_notes = true;
            matches += 1;
            e.mark_period();
            loop {
                let before = e.notes.len();
                let z = e.bz;
                e.tick();
                if e.time_up() && !e.end_period() {
                    break;
                }
                for n in &e.notes[before..] {
                    let NoteKind::DivingHeader { player } = n.kind else { continue };
                    let i = (0..e.agents.len()).find(|&i| e.agents[i].player.id == player).unwrap();
                    let team = usize::from(n.team);
                    assert!(z < 2.5, "only a low ball is dived at, not one at {z} m a moment before");
                    let (to_theirs, to_ours) = (dist(e.pos(i), e.goal_centre(team)), dist(e.pos(i), e.goal_centre(1 - team)));
                    assert!(to_theirs < 18.0 || to_ours < 18.0, "only near a goal: {to_theirs} {to_ours} at {:?}, ball {:?} z {z}", e.pos(i), e.ball_pos());
                    if to_theirs < to_ours {
                        attacking += 1;
                    } else {
                        defending += 1;
                    }
                }
            }
        }
        assert!(attacking > 0 && defending > 0, "both attackers and defenders dive: {attacking} and {defending}");
        assert!(attacking + defending < 12 * matches, "diving is the exception: {} in {matches} matches", attacking + defending);
    }

    #[test]
    fn computer_managers_warm_up_substitutes() {
        let (a, b) = (with_bench(1), with_bench(2));
        let mut live = LiveMatch::new(a, b, conditions(7), [true, false]);
        let mut warmed = false;
        while !live.finished() {
            live.advance(60.0);
            let snap = live.snapshot();
            assert!(snap.bench_prep.iter().all(|p| p.team == 0 || p.warming.is_none() || snap.minute >= 47), "nobody warms up in the first half");
            warmed |= snap.bench_prep.iter().any(|p| p.team == 1 && p.warming.is_some());
            assert!(snap.bench_prep.iter().filter(|p| p.team == 1 && p.warming.is_some()).count() <= 3);
        }
        assert!(warmed, "the computer side gets substitutes warming up");
    }

    #[test]
    fn live_talks_and_notes() {
        let (a, b) = (with_bench(1), with_bench(2));
        let mut live = LiveMatch::new(a.clone(), b.clone(), conditions(7), [true, false]);
        let first = live.advance(600.0);
        let mut notes = first.notes.len();
        let reply = live.command(0, MatchCommand::Talk { player: a.starters[5].id, shout: Shout::Encourage }).unwrap();
        assert!(reply.contains(&a.starters[5].name));
        assert!(live.command(0, MatchCommand::Talk { player: b.starters[5].id, shout: Shout::Praise }).is_err(), "only your own players");
        while !live.finished() {
            notes += live.advance(600.0).notes.len();
        }
        assert!(notes > 0, "corners and fouls are noted for the commentary");
    }

    #[test]
    fn roles_and_instructions_change_play() {
        // Not balancing: just proof that the settings reach the pitch.
        let run = |f: &dyn Fn(&mut TeamSheet)| {
            let (mut a, b) = (sheet(1), sheet(2));
            f(&mut a);
            let mut shots = 0;
            let mut fouls = 0;
            for seed in 0..6 {
                let o = simulate_with(&a, &b, &conditions(seed), false);
                shots += o.stats[0].shots;
                fouls += o.stats[0].fouls;
            }
            (shots, fouls)
        };
        let base = run(&|_| {});
        let shoot = run(&|s| {
            s.instructions.shots = crate::tactics::Amount::More;
            s.plans = s
                .slots
                .iter()
                .map(|sl| {
                    let mut p = SlotPlan::default_for(sl.position);
                    p.instructions.shooting = 1;
                    p
                })
                .collect();
        });
        assert!(shoot.0 > base.0, "shoot more: {shoot:?} v {base:?}");
        let rough = run(&|s| {
            s.instructions.tackling = Tackling::GetStuckIn;
            s.instructions.pressing = 90;
        });
        assert!(rough.1 > base.1, "get stuck in: {rough:?} v {base:?}");
    }

    /// Every team instruction, player instruction, role, set-piece routine
    /// and opposition instruction reaches the engine: changing it changes
    /// what happens in the same matches.
    #[test]
    fn every_tactical_setting_changes_the_match() {
        use crate::tactics::*;
        let fingerprint_n = |a: &TeamSheet, b: &TeamSheet, n: u64| -> Vec<i64> {
            (0..n)
                .map(|seed| {
                    let o = simulate_with(a, b, &conditions(seed), true);
                    let r = o.replay.unwrap();
                    // Position of every home player summed over the match.
                    let mut sum = 0i64;
                    for f in r.frames.chunks(r.frame_len) {
                        for v in &f[3..25] {
                            sum += i64::from(*v);
                        }
                    }
                    sum + 1_000_000 * i64::from(o.stats[0].passes) + 10_000 * i64::from(o.stats[0].tackles)
                })
                .collect()
        };
        let fingerprint = |a: &TeamSheet, b: &TeamSheet| fingerprint_n(a, b, 6);
        let mut base_a = sheet(1);
        base_a.bench = with_bench(1).bench;
        let b = sheet(2);
        let base = fingerprint(&base_a, &b);
        let check = |name: &str, f: &dyn Fn(&mut TeamSheet)| {
            let mut a = base_a.clone();
            f(&mut a);
            assert_ne!(fingerprint(&a, &b), base, "{name} changed nothing");
        };
        let ins = |name: &str, f: &dyn Fn(&mut Instructions)| check(name, &|s| f(&mut s.instructions));
        ins("reception feet", &|i| i.reception = Reception::Feet);
        ins("reception space", &|i| i.reception = Reception::Space);
        ins("dribbling less", &|i| i.dribbling = Amount::Less);
        ins("dribbling more", &|i| i.dribbling = Amount::More);
        ins("overlap", &|i| i.support_runs = SupportRuns::OverlapBoth);
        ins("underlap", &|i| i.support_runs = SupportRuns::UnderlapLeft);
        ins("early crosses", &|i| i.patience = Patience::EarlyCrosses);
        ins("work into box", &|i| i.patience = Patience::WorkIntoBox);
        ins("shots less", &|i| i.shots = Amount::Less);
        ins("shots more", &|i| i.shots = Amount::More);
        ins("floated", &|i| i.cross_style = CrossStyle::Floated);
        ins("whipped", &|i| i.cross_style = CrossStyle::Whipped);
        ins("low crosses", &|i| i.cross_style = CrossStyle::Low);
        ins("focus centre", &|i| i.focus = Focus::Centre);
        ins("disciplined", &|i| i.creative_freedom = 20);
        ins("play through press", &|i| i.build_up = BuildUp::PlayThrough);
        ins("bypass press", &|i| i.build_up = BuildUp::Bypass);
        ins("goal kicks short", &|i| i.distribution = Distribution::Short);
        ins("goal kicks long", &|i| i.distribution = Distribution::Long);
        ins("keeper to centre-backs", &|i| i.gk_target = GkTarget::CentreBacks);
        ins("keeper to flanks", &|i| i.gk_target = GkTarget::Flanks);
        ins("keeper quickly", &|i| i.gk_speed = GkSpeed::Quickly);
        ins("keeper slowly", &|i| i.gk_speed = GkSpeed::SlowDown);
        ins("counter-press", &|i| i.on_loss = OnLoss::CounterPress);
        ins("regroup", &|i| i.on_loss = OnLoss::Regroup);
        ins("counter", &|i| i.on_win = OnWin::Counter);
        ins("hold shape", &|i| i.on_win = OnWin::HoldShape);
        ins("low block", &|i| i.engagement = 10);
        ins("step up", &|i| i.line_behaviour = LineBehaviour::StepUp);
        ins("drop off", &|i| i.line_behaviour = LineBehaviour::DropOff);
        ins("trap inside", &|i| i.trap = Trap::Inside);
        ins("stay on feet", &|i| i.tackling = Tackling::StayOnFeet);
        ins("stop crosses", &|i| i.cross_engagement = CrossEngagement::Stop);
        ins("invite crosses", &|i| i.cross_engagement = CrossEngagement::Invite);
        ins("prevent short keeper", &|i| i.prevent_short_gk = true);
        ins("tight marking", &|i| i.tight_marking = true);
        // The detailed instructions.
        let adv = |name: &str, f: &dyn Fn(&mut Advanced)| check(name, &|s| f(&mut s.instructions.advanced));
        // A switch of play is a long ball across the pitch, a handful a
        // match: it takes more than six matches for the instruction to show.
        let base12 = fingerprint_n(&base_a, &b, 12);
        for (name, amount) in [("switch play more", Amount::More), ("switch play less", Amount::Less)] {
            let mut a = base_a.clone();
            a.instructions.advanced.switch_play = amount;
            assert_ne!(fingerprint_n(&a, &b, 12), base12, "{name} changed nothing");
        }
        // Time wasting only does anything while the side is ahead, which
        // six matches need not give it.
        let mut a = base_a.clone();
        a.instructions.time_wasting = true;
        assert_ne!(fingerprint_n(&a, &b, 12), base12, "time wasting changed nothing");
        a.instructions.advanced.waste_level = Amount::More;
        assert_ne!(fingerprint_n(&a, &b, 12), base12, "waste a lot of time changed nothing");
        adv("half-spaces", &|a| a.half_spaces = true);
        adv("third-man runs", &|a| a.third_man_runs = true);
        adv("overload left", &|a| a.overload = Overload::Left);
        adv("overload centre", &|a| a.overload = Overload::Centre);
        adv("cutbacks", &|a| a.cutbacks = true);
        adv("late runs", &|a| a.late_runs = true);
        adv("more in the box", &|a| a.box_presence = Amount::More);
        adv("fewer in the box", &|a| a.box_presence = Amount::Less);
        adv("near post", &|a| a.post_focus = PostFocus::NearPost);
        adv("far post", &|a| a.post_focus = PostFocus::FarPost);
        adv("play for set pieces", &|a| a.play_for_set_pieces = true);
        adv("keeper in build-up", &|a| a.keeper_in_build_up = true);
        adv("midfielder drops in", &|a| a.drop_midfielder = true);
        adv("narrow", &|a| a.compactness = 1);
        adv("wide out of possession", &|a| a.compactness = -1);
        adv("short between lines", &|a| a.vertical_compactness = 1);
        adv("defend wide", &|a| a.defensive_width = 1);
        adv("rest defence", &|a| a.rest_defence = 5);
        adv("press wide", &|a| a.press_zone = PressZone::Wide);
        adv("press centre", &|a| a.press_zone = PressZone::Central);
        adv("back-pass trigger", &|a| a.trigger_back_pass = true);
        adv("touchline trigger", &|a| a.trigger_touchline = true);
        adv("poor-touch trigger", &|a| a.trigger_poor_touch = true);
        adv("man marking", &|a| a.marking = MarkingScheme::Man);
        adv("zonal marking", &|a| a.marking = MarkingScheme::Zonal);
        adv("double up wide", &|a| a.double_wide = true);
        adv("track runners", &|a| a.track_runners = true);
        adv("protect the box", &|a| a.defend_zone = DefendZone::Box);
        adv("protect the centre", &|a| a.defend_zone = DefendZone::Centre);
        adv("protect the flanks", &|a| a.defend_zone = DefendZone::Flanks);
        check("long counter-press", &|s| {
            s.instructions.on_loss = OnLoss::CounterPress;
            s.instructions.advanced.counter_press_secs = 10;
        });
        // How well drilled the side is.
        let drill = |name: &str, f: &dyn Fn(&mut crate::matchsim::Drill)| check(name, &|s| f(&mut s.drill));
        drill("not drilled in possession", &|d| d.in_possession = 0.3);
        drill("not drilled out of possession", &|d| d.out_of_possession = 0.3);
        drill("not drilled pressing", &|d| d.pressing = 0.3);
        drill("not drilled building up", &|d| d.build_up = 0.3);
        // Personality: players who do their own thing.
        check("undisciplined players", &|s| {
            for p in &mut s.starters {
                p.discipline = 10;
            }
        });
        for (k, v) in [(0, 20u8), (1, 80), (2, 85), (3, 80), (4, 85), (5, 85)] {
            ins("slider", &|i| match k {
                0 => i.mentality = v,
                1 => i.line_height = v,
                2 => i.pressing = v,
                3 => i.tempo = v,
                4 => i.width = v,
                _ => i.directness = v,
            });
        }
        // Player instructions, on every outfield slot.
        let pi = |name: &str, f: &dyn Fn(&mut PlayerInstructions)| {
            check(name, &|s| {
                s.plans = s
                    .slots
                    .iter()
                    .map(|sl| {
                        let mut p = SlotPlan::default_for(sl.position);
                        f(&mut p.instructions);
                        p
                    })
                    .collect()
            })
        };
        pi("channels", &|p| p.channels = true);
        pi("cut inside", &|p| p.dribble_direction = DribbleDirection::CutInside);
        pi("run wide", &|p| p.dribble_direction = DribbleDirection::RunWide);
        pi("hold up", &|p| p.hold_up = true);
        pi("cross from byline", &|p| p.cross_from = CrossFrom::Byline);
        pi("cross from deep", &|p| p.cross_from = CrossFrom::Deep);
        pi("cross to far post", &|p| p.cross_target = CrossTarget::FarPost);
        pi("cross to target", &|p| p.cross_target = CrossTarget::TargetForward);
        pi("hold position", &|p| p.hold_position = true);
        pi("roam", &|p| p.roam = true);
        pi("forward runs", &|p| p.forward_runs = 1);
        pi("width", &|p| p.width = 1);
        pi("pressing", &|p| p.pressing = 1);
        pi("tackling", &|p| p.tackling = -1);
        pi("mark tightly", &|p| p.mark_tightly = true);
        pi("mark position", &|p| p.mark_position = Some(ST));
        pi("mark player", &|p| p.mark_player = Some(209));
        pi("stay back", &|p| p.stay_back = true);
        pi("attack the half-space", &|p| p.attack_space = AttackSpace::HalfSpace);
        pi("attack wide", &|p| p.attack_space = AttackSpace::Wide);
        pi("attack the box", &|p| p.attack_space = AttackSpace::Box);
        pi("more through balls", &|p| p.through_balls = 1);
        pi("fewer through balls", &|p| p.through_balls = -1);
        pi("cut it back", &|p| p.cutbacks = true);
        pi("weak side", &|p| p.weak_side = true);
        pi("third man", &|p| p.third_man = true);
        pi("stay forward", &|p| p.stay_forward = true);
        pi("drop deeper", &|p| p.drop_deeper = true);
        pi("press their striker", &|p| p.press_player = Some(209));
        pi("protect slot 2", &|p| p.protect = Some(2));
        pi("shadow the playmaker", &|p| p.shadow_playmaker = true);
        pi("cover the full-back", &|p| p.cover_full_back = true);
        pi("stay in a zone", &|p| p.zone = Some(MoveZone { x0: 0.3, x1: 0.6, y0: 0.2, y1: 0.8 }));
        // A match plan, and a planned substitution.
        check("match plan", &|s| {
            s.match_plan.rules = vec![PlanRule {
                name: "Go for it".into(),
                when: PlanWhen { from_minute: 30, ..Default::default() },
                then: PlanAction { preset: PlanPreset::ChaseGoal, formation: Some("4-3-3".into()), ..Default::default() },
                revert: false,
            }]
        });
        check("planned substitution", &|s| {
            s.match_plan.subs = vec![PlannedSub { minute: 50, off: Some(s.starters[9].id), on: Some(s.bench[2].id), score: ScoreState::Any }]
        });
        // Every role, in and out of possession, wherever it fits.
        for &role in Role::ALL {
            let Some(k) = base_a.slots.iter().position(|s| role.fits(s.position)) else {
                // Roles for slots a 4-4-2 does not have are checked below.
                continue;
            };
            let pos = base_a.slots[k].position;
            if role == crate::tactics::roles::default_role(pos) {
                continue;
            }
            check(&format!("{role:?}"), &|s| {
                s.plans = s.slots.iter().map(|sl| SlotPlan::default_for(sl.position)).collect();
                s.plans[k] = if role.in_possession() { SlotPlan::new(role, None) } else { SlotPlan::new(crate::tactics::roles::default_role(pos), Some(role)) };
            });
        }
        // A separate shape without the ball.
        check("out-of-possession shape", &|s| s.oop_slots = map_shape(&s.slots, &formation_slots("4-1-4-1")));
        // Pressing triggers, partnerships and Plan B.
        adv("sideways-pass trigger", &|a| a.trigger_sideways = true);
        adv("full-back trigger", &|a| a.trigger_full_back = true);
        for kind in crate::tactics::PartnerKind::ALL {
            let (a, b) = match kind {
                crate::tactics::PartnerKind::CoverPair => (2, 3),
                crate::tactics::PartnerKind::Overlap => (1, 6),
                crate::tactics::PartnerKind::SwitchFlanks => (6, 9),
                _ => (9, 10),
            };
            adv(kind.label(), &|x| x.partnerships = vec![crate::tactics::Partnership { a, b, kind }]);
        }
        // Phase setups, painted zones, keeper distribution, drawn runs and custom roles.
        ins("phase setups", &|i| {
            i.phases.build_up.tempo = Some(10);
            i.phases.final_third.shots = Some(Amount::More);
        });
        ins("quick throws", &|i| i.distribution = Distribution::QuickThrow);
        ins("long to the target man", &|i| i.distribution = Distribution::TargetMan);
        adv("painted press zones", &|a| a.painted.press = vec![3, 4, 5, 9, 10, 11]);
        adv("painted protect zones", &|a| a.painted.protect = vec![0, 6, 12]);
        check("drawn run", &|s| {
            s.plans = s.slots.iter().map(|sl| SlotPlan::default_for(sl.position)).collect();
            s.plans[7].instructions.run = Some(CustomRun { x: 0.85, y: 0.15, when: RunWhen::Always });
        });
        check("custom role", &|s| {
            s.plans = s.slots.iter().map(|sl| SlotPlan::default_for(sl.position)).collect();
            let base = s.plans[6].role;
            s.plans[6].custom = Some(CustomRole {
                id: "c".into(),
                name: "Mine".into(),
                base,
                tweaks: RoleTweaks { advance: 2, runs: 2, ..Default::default() },
                note: String::new(),
                legend: None,
            });
        });
        check("plan B", &|s| {
            let slots = formation_slots("4-3-3");
            let plans = slots
                .iter()
                .map(|sl| if Role::Mezzala.fits(sl.position) { SlotPlan::new(Role::Mezzala, None) } else { SlotPlan::default_for(sl.position) })
                .collect();
            let switch = crate::tactics::TacticSwitch { name: "B".into(), formation: "4-3-3".into(), instructions: Instructions::balanced(), slots, plans };
            s.match_plan.rules = vec![PlanRule {
                name: "Plan B".into(),
                when: PlanWhen { from_minute: 20, ..Default::default() },
                then: PlanAction { tactic: Some("B".into()), switch: Some(Box::new(switch)), ..Default::default() },
                revert: false,
            }]
        });
        // Opposition instructions.
        let opp = |name: &str, o: OppInstruction| check(name, &|s| s.opposition = vec![o.clone()]);
        opp("press their striker", OppInstruction { position: Some(ST), press: 1, ..Default::default() });
        opp("tight on their striker", OppInstruction { position: Some(ST), tight: true, ..Default::default() });
        opp("tackle their midfield hard", OppInstruction { position: Some(CM), tackle: 1, ..Default::default() });
        opp("show their wingers onto the weaker foot", OppInstruction { position: Some(LW), show: ShowFoot::Weaker, ..Default::default() });
        // Set pieces.
        let routine = |kind: RoutineKind, delivery: Delivery| {
            let mut sp = SetPieces { routines: vec![setpieces::template(kind, delivery)], ..Default::default() };
            match kind {
                RoutineKind::Corner => (sp.corner_left, sp.corner_right) = (Some(0), Some(0)),
                RoutineKind::FreeKick => (sp.free_kick_left, sp.free_kick_right) = (Some(0), Some(0)),
                RoutineKind::ThrowIn => (sp.throw_left, sp.throw_right) = (Some(0), Some(0)),
            }
            sp
        };
        for d in [Delivery::NearPost, Delivery::FarPost, Delivery::Centre, Delivery::Short] {
            check(&format!("corners {d:?}"), &|s| s.set_pieces = routine(RoutineKind::Corner, d));
        }
        check("free kicks crossed", &|s| s.set_pieces = routine(RoutineKind::FreeKick, Delivery::FarPost));
        check("free kicks short", &|s| {
            s.set_pieces = routine(RoutineKind::FreeKick, Delivery::Short);
            s.set_pieces.routines[0].choice = FreeKickChoice::Short;
        });
        check("corner decoys", &|s| {
            s.set_pieces = routine(RoutineKind::Corner, Delivery::FarPost);
            for j in &mut s.set_pieces.routines[0].jobs {
                if j.task == Task::Blocker {
                    j.task = Task::Decoy;
                }
            }
        });
        check("short throws", &|s| {
            s.set_pieces = routine(RoutineKind::ThrowIn, Delivery::Short);
            s.set_pieces.routines[0].throw = ThrowStyle::Short;
        });
        check("not drilled at set pieces", &|s| {
            s.set_pieces = routine(RoutineKind::Corner, Delivery::FarPost);
            s.drill.set_pieces = 0.0;
        });
        check("long throws", &|s| {
            s.set_pieces = routine(RoutineKind::ThrowIn, Delivery::NearPost);
            s.takers.long_throws = Some(s.starters[3].id);
        });
        check("clear defensive throws", &|s| s.set_pieces.defensive_throws = ThrowStyle::Long);
        // Defending corners: only a few per match, so look at more matches.
        let base = fingerprint_n(&base_a, &b, 40);
        let mut b2 = b.clone();
        b2.set_pieces.corner_marking = Marking::Zonal;
        assert_ne!(fingerprint_n(&base_a, &b2, 40), base, "zonal marking at corners changed nothing");
        b2.set_pieces.corner_marking = Marking::Mixed;
        b2.set_pieces.corner_forwards = 2;
        assert_ne!(fingerprint_n(&base_a, &b2, 40), base, "leaving forwards up at corners changed nothing");
        b2.set_pieces.corner_forwards = 0;
        b2.set_pieces.wall = 6;
        assert_ne!(fingerprint_n(&base_a, &b2, 40), base, "a bigger wall changed nothing");
        b2.set_pieces.wall = 0;
        b2.set_pieces.assignments = base_a.starters.iter().enumerate().map(|(k, p)| MarkJob { slot: (10 - k % 10) as u8, player: p.id }).collect();
        assert_ne!(fingerprint_n(&base_a, &b2, 40), base, "set-piece marking jobs changed nothing");
    }

    /// Roles visibly change where players go: the average spot with the
    /// ball moves the way the role says. Eight matches each: over four, a
    /// libero's step into midfield (worth about 0.015 of the pitch) is
    /// within the noise.
    #[test]
    fn roles_move_where_they_say() {
        use crate::tactics::*;
        let base = {
            let mut s = sheet(1);
            s.formation = "4-3-3".into();
            s.slots = formation_slots("4-3-3");
            // The named spots put central midfielders in the half-spaces
            // already; start them a little narrower so the mezzala has
            // somewhere to drift.
            for sl in s.slots.iter_mut().filter(|sl| sl.position == CM) {
                sl.y = 0.5 + (sl.y - 0.5) * 0.8;
            }
            s.plans = s.slots.iter().map(|sl| SlotPlan::default_for(sl.position)).collect();
            s
        };
        let opp = sheet(2);
        let find = |pos: Position, left: bool| base.slots.iter().position(|s| s.position == pos && (s.y < 0.5) == left).unwrap();
        // Average spot (in, out) of the player in slot k over a few matches.
        let spot = |k: usize, role: Role| -> ((f32, f32), (f32, f32)) {
            let mut a = base.clone();
            a.plans[k] = SlotPlan::new(role, None).valid_for(a.slots[k].position);
            let id = a.starters[k].id;
            let (mut i, mut o, n) = ((0.0, 0.0), (0.0, 0.0), 8.0);
            for seed in 0..8 {
                let out = simulate_with(&a, &opp, &conditions(seed), true);
                let an = out.analysis.unwrap();
                let p = an.players.iter().find(|p| p.id == id).unwrap();
                i = (i.0 + p.avg_in.0 / n, i.1 + p.avg_in.1 / n);
                o = (o.0 + p.avg_out.0 / n, o.1 + p.avg_out.1 / n);
            }
            (i, o)
        };
        let wide = |p: (f32, f32)| (p.1 - 0.5).abs();
        let dm = base.slots.iter().position(|s| s.position == DM).or_else(|| base.slots.iter().position(|s| s.position == CM)).unwrap();
        let (reg, dmid) = (spot(dm, Role::Regista), spot(dm, crate::tactics::roles::default_role(base.slots[dm].position)));
        assert!(reg.0 .0 < dmid.0 .0 - 0.01, "the regista drops deeper: {reg:?} v {dmid:?}");
        let cm = base.slots.iter().position(|s| s.position == CM && s.y < 0.45).unwrap();
        let (mez, cmid) = (spot(cm, Role::Mezzala), spot(cm, Role::CentralMidfielder));
        assert!(wide(mez.0) > wide(cmid.0) + 0.02, "the mezzala drifts into the half-space: {mez:?} v {cmid:?}");
        let lw = find(LW, true);
        let (raum, wing) = (spot(lw, Role::Raumdeuter), spot(lw, Role::Winger));
        assert!(wide(raum.0) < wide(wing.0) - 0.03, "the raumdeuter leaves the flank: {raum:?} v {wing:?}");
        let lb = find(LB, true);
        let (flu, fb) = (spot(lb, Role::Fluidificante), spot(lb, Role::FullBack));
        assert!(flu.0 .0 > fb.0 .0 + 0.02, "the fluidificante gets forward: {flu:?} v {fb:?}");
        let cb = find(CB, true);
        let (lib, centre) = (spot(cb, Role::Libero), spot(cb, Role::CentreBack));
        assert!(lib.0 .0 > centre.0 .0 + 0.01, "the libero steps into midfield: {lib:?} v {centre:?}");
        assert!(lib.1 .0 < centre.1 .0, "and sweeps behind without the ball: {lib:?} v {centre:?}");
    }

    #[test]
    fn match_plans_fire_and_revert() {
        use crate::tactics::*;
        let (mut a, b) = (sheet(1), sheet(2));
        a.match_plan.rules = vec![
            PlanRule {
                name: "Lead".into(),
                when: PlanWhen { score: ScoreState::Winning, ..Default::default() },
                then: PlanAction { preset: PlanPreset::ProtectLead, ..Default::default() },
                revert: true,
            },
            PlanRule {
                name: "Shape".into(),
                when: PlanWhen { from_minute: 70, ..Default::default() },
                then: PlanAction { formation: Some("5-3-2".into()), ..Default::default() },
                revert: false,
            },
        ];
        let mut e = Engine::new(a, b, conditions(3), false);
        e.keep_notes = true;
        e.goals = [1, 0];
        e.clock = 30.0 * 60.0;
        e.run_plans();
        assert!(e.sheets[0].instructions.mentality <= 25, "protecting the lead");
        assert!(e.sheets[0].instructions.time_wasting);
        e.goals = [1, 1];
        e.run_plans();
        assert_eq!(e.sheets[0].instructions, Instructions::balanced(), "back to normal once level");
        e.clock = 71.0 * 60.0;
        e.run_plans();
        assert_eq!(e.sheets[0].formation, "5-3-2");
        assert_eq!(e.agents.iter().filter(|a| a.team == 0 && a.on_pitch && a.slot.position == CB).count(), 3);
        assert!(e.notes.iter().any(|n| matches!(&n.kind, NoteKind::Tactical { .. })));
        // A whole match with a plan plays through.
        let o = simulate_with(&e.sheets[0].clone(), &sheet(2), &conditions(4), false);
        assert!(o.analysis.is_some());
    }

    #[test]
    fn analysis_is_recorded() {
        let o = simulate_with(&with_bench(1), &with_bench(2), &conditions(2), false);
        let a = o.analysis.expect("analysis");
        assert_eq!(a.players.iter().filter(|p| p.team == 0).count() >= 11, true);
        let shots: usize = a.shots.len();
        assert_eq!(shots, usize::from(o.stats[0].shots + o.stats[1].shots));
        let goals = a.shots.iter().filter(|s| s.goal).count();
        assert_eq!(
            goals,
            usize::from(o.home_goals + o.away_goals) - o.events.iter().filter(|e| matches!(e.kind, EventKind::Goal { own_goal: true, .. })).count()
        );
        for t in &a.teams {
            assert!(t.heat.iter().sum::<u16>() > 1000);
            assert!(t.network.iter().map(|e| e.2).sum::<u16>() > 100);
            assert!(t.directions.iter().sum::<u16>() > 100);
        }
        let passes: u16 = a.players.iter().filter(|p| p.team == 0).map(|p| p.passes_completed).sum();
        assert_eq!(passes, o.stats[0].passes_completed);
        assert!(a.players.iter().all(|p| (0.0..=1.0).contains(&p.avg_in.0)));
        assert!(!a.actions.is_empty());
        assert!(a.field_tilt > 0.0 && a.field_tilt < 100.0);
    }

    #[test]
    fn assistant_suggests_changes() {
        let (a, b) = (with_bench(1), with_bench(2));
        let mut e = Engine::new(a, b, conditions(3), false);
        e.goals = [0, 1];
        e.clock = 70.0 * 60.0;
        let s = e.suggestions(0);
        assert!(s.iter().any(|x| x.preset == PlanPreset::ChaseGoal), "{s:?}");
        let s = e.suggestions(1);
        assert!(!s.iter().any(|x| x.preset == PlanPreset::ChaseGoal));
        e.clock = 80.0 * 60.0;
        assert!(e.suggestions(1).iter().any(|x| x.preset == PlanPreset::ProtectLead));
    }

    #[test]
    fn delegating_and_reverting_in_a_live_match() {
        let mut m = LiveMatch::new(with_bench(1), with_bench(2), conditions(6), [true, false]);
        m.advance(600.0);
        let mut ins = Instructions::balanced();
        ins.mentality = 90;
        m.command(0, MatchCommand::Instructions { instructions: ins }).unwrap();
        m.command(0, MatchCommand::Revert).unwrap();
        assert_eq!(m.snapshot().instructions[0], Instructions::balanced());
        m.command(0, MatchCommand::Preset { preset: PlanPreset::SitDeep }).unwrap();
        assert!(m.snapshot().instructions[0].engagement <= 25);
        m.command(0, MatchCommand::Delegate { on: true }).unwrap();
        assert!(m.snapshot().delegated[0]);
        assert!(m.command(1, MatchCommand::Delegate { on: true }).is_err());
        m.command(0, MatchCommand::Delegate { on: false }).unwrap();
        assert!(!m.snapshot().delegated[0]);
        m.command(0, MatchCommand::Delegate { on: true }).unwrap();
        let o = m.finish();
        assert!(o.analysis.is_some());
    }

    #[test]
    fn shapes_shift_gradually() {
        use crate::tactics::*;
        // A side that defends in a deep 5-3-2 and attacks in a 3-4-3: its
        // players never jump across the pitch when the ball changes hands.
        let mut a = sheet(1);
        a.formation = "3-4-3".into();
        a.slots = formation_slots("3-4-3");
        a.oop_slots = map_shape(&a.slots, &formation_slots("5-3-2"));
        // Jumps faster than anyone can run only happen at restarts, where
        // players are placed; a sudden switch of shape would add many more.
        let jumps = |a: &TeamSheet| {
            let r = simulate_with(a, &sheet(2), &conditions(5), true).replay.unwrap();
            let mut n = 0;
            for w in r.frames.chunks(r.frame_len).collect::<Vec<_>>().windows(2) {
                for p in 0..11 {
                    let (x0, y0, x1, y1) = (w[0][3 + 2 * p], w[0][4 + 2 * p], w[1][3 + 2 * p], w[1][4 + 2 * p]);
                    if x0 >= 0 && x1 >= 0 && (f32::from(x1 - x0).powi(2) + f32::from(y1 - y0).powi(2)).sqrt() / 10.0 > 7.0 {
                        n += 1;
                    }
                }
            }
            n
        };
        let mut plain = a.clone();
        plain.oop_slots = vec![];
        let (with, without) = (jumps(&a), jumps(&plain));
        eprintln!("jumps with {with} without {without}");
        assert!(with <= without + 40, "{with} sudden jumps with two shapes, {without} with one");
    }

    #[test]
    fn ai_managers_change_tactics_late_on() {
        let (a, b) = (sheet(1), sheet(2));
        let mut e = Engine::new(a, b, conditions(3), false);
        e.goals = [0, 1];
        e.clock = 71.0 * 60.0;
        e.ai_tactics();
        assert!(e.sheets[0].instructions.mentality >= 62, "losing side chases the game");
        assert!(e.sheets[1].instructions.mentality <= 42, "winning side protects the lead");
        // An equaliser: both go back towards their starting plans.
        e.goals = [1, 1];
        e.clock = 72.0 * 60.0;
        e.ai_tactics();
        assert_eq!(e.sheets[1].instructions.mentality, e.ai_base[1].as_ref().unwrap().mentality, "level again: back to the plan");
        e.manual = [true, false];
        e.sheets[0].instructions.mentality = 50;
        e.clock = 80.0 * 60.0;
        e.ai_tactics();
        assert_eq!(e.sheets[0].instructions.mentality, 50, "a human-managed side is left alone");
    }

    #[test]
    fn energy_cap_and_devstudio_headroom() {
        use crate::tuning::{self, TuningSet, Values};
        // Default headroom is 0.15 so a 79% fitness player can still reach 94% short-burst energy.
        assert!((energy_cap(0.79) - 0.94).abs() < 1e-5, "+15% headroom above fitness by default");
        assert!((energy_cap(0.65) - 0.80).abs() < 1e-5, "+15% headroom at 65% fitness");

        let mut hard = TuningSet::default();
        hard.values.insert("engine.energy.cap_headroom".into(), 0.0);
        tuning::with_values(&Values::of(&hard), || {
            assert!((energy_cap(0.65) - 0.65).abs() < 1e-5, "hard cap at fitness when headroom = 0");
        });

        let mut plus25 = TuningSet::default();
        plus25.values.insert("engine.energy.cap_headroom".into(), 0.25);
        tuning::with_values(&Values::of(&plus25), || {
            assert!((energy_cap(0.65) - 0.90).abs() < 1e-5, "+25% headroom above fitness");
            assert!((energy_cap(0.90) - 1.0).abs() < 1e-5, "clamped at 100%");
        });

        let mut always_full = TuningSet::default();
        always_full.values.insert("engine.energy.cap_headroom".into(), 1.0);
        tuning::with_values(&Values::of(&always_full), || {
            assert!((energy_cap(0.40) - 1.0).abs() < 1e-5, "always 0-100% when headroom = 1");
        });
    }

    #[test]
    fn energy_drains_by_stamina_and_refills_by_natural_fitness() {
        let (a, b) = (sheet(1), sheet(2));
        let mut e = Engine::new(a, b, conditions(11), false);
        e.ball = Ball::Free;
        // Compare two outfield players sprinting identically: agent 1 (high stamina) vs agent 2 (low stamina).
        e.agents[1].eff.stamina = 90;
        e.agents[2].eff.stamina = 30;
        e.agents[1].fitness = 0.85;
        e.agents[2].fitness = 0.85;
        e.agents[1].burst = 0.85;
        e.agents[2].burst = 0.85;
        e.agents[1].vx = 7.5;
        e.agents[2].vx = 7.5;
        e.agents[1].want_burst = true;
        e.agents[2].want_burst = true;
        for _ in 0..16 {
            e.step += 1;
            e.drain_energy();
        }
        assert!(e.agents[1].burst < 0.85 && e.agents[2].burst < 0.85, "sprinting drains burst energy");
        assert!(
            e.agents[1].burst > e.agents[2].burst + 0.05,
            "high stamina drains slower: high={} low={}",
            e.agents[1].burst,
            e.agents[2].burst
        );

        // Now empty both and walk: high natural fitness refills noticeably faster and stops at fitness cap.
        e.agents[1].eff.natural_fitness = 92;
        e.agents[2].eff.natural_fitness = 30;
        e.agents[1].fitness = 0.70;
        e.agents[2].fitness = 0.70;
        e.agents[1].burst = 0.0;
        e.agents[2].burst = 0.0;
        e.agents[1].burst_cd = 0.0;
        e.agents[2].burst_cd = 0.0;
        e.agents[1].vx = 1.0;
        e.agents[2].vx = 1.0;
        e.agents[1].want_burst = false;
        e.agents[2].want_burst = false;
        for _ in 0..60 {
            e.step += 1;
            e.drain_energy();
        }
        assert!(
            e.agents[1].burst > e.agents[2].burst + 0.05,
            "high natural fitness refills faster: high={} low={}",
            e.agents[1].burst,
            e.agents[2].burst
        );
        // Long rest refills up to the energy cap (fitness plus the
        // CAP_HEADROOM a fit player can still reach) and never past it.
        for _ in 0..1200 {
            e.step += 1;
            e.drain_energy();
        }
        let cap = energy_cap(e.agents[1].fitness);
        assert!(e.agents[1].burst <= cap + 1e-4, "cap respected: burst {} cap {cap}", e.agents[1].burst);
        assert!(e.agents[1].burst >= cap - 0.02, "refilled to cap: burst {} cap {cap}", e.agents[1].burst);
    }

    #[test]
    fn energy_scales_all_physicals_and_overdraft_is_tunable() {
        use crate::tuning::{self, TuningSet, Values};
        let (a, b) = (sheet(1), sheet(2));
        let mut e = Engine::new(a, b, conditions(12), false);
        e.ball = Ball::Free;
        e.agents[1].fitness = 0.90;
        e.agents[1].burst = 0.90;
        let full_speed = e.max_speed(1);
        let full_strength = e.phys_attr(1, |x| x.strength);
        let full_accel = e.move_attr(1, |x| x.acceleration);

        e.agents[1].burst = 0.0;
        e.agents[1].overdrafting = false;
        let empty_speed = e.max_speed(1);
        let empty_strength = e.phys_attr(1, |x| x.strength);
        let empty_accel = e.move_attr(1, |x| x.acceleration);
        assert!(full_speed > empty_speed * 1.15, "empty energy cuts sprint speed");
        assert!(full_accel > empty_accel * 1.15, "empty energy cuts acceleration");
        assert!(full_strength > empty_strength * 1.15, "empty energy cuts physical power by default");

        // Setting physical_impact = 0 in DevStudio makes Energy movement-only.
        let mut move_only = TuningSet::default();
        move_only.values.insert("engine.energy.physical_impact".into(), 0.0);
        tuning::with_values(&Values::of(&move_only), || {
            let s_empty = e.phys_attr(1, |x| x.strength);
            e.agents[1].burst = 0.90;
            let s_full = e.phys_attr(1, |x| x.strength);
            assert!((s_empty - s_full).abs() < 1e-5, "physical_impact=0 disables non-movement scaling");
        });

        // Overdrafting: pushing on empty energy activates overdraft and burns extra fitness.
        let mut e_od = Engine::new(sheet(1), sheet(2), conditions(13), false);
        let mut e_conserve = Engine::new(sheet(1), sheet(2), conditions(13), false);
        e_od.ball = Ball::Free;
        e_conserve.ball = Ball::Free;
        e_od.sheets[0].instructions.advanced.energy_effort = Amount::More;
        e_conserve.sheets[0].instructions.advanced.energy_effort = Amount::Less;
        for eng in [&mut e_od, &mut e_conserve] {
            eng.agents[1].fitness = 0.80;
            eng.agents[1].burst = 0.0;
            eng.agents[1].vx = 6.5;
            eng.agents[1].want_burst = true;
        }
        for _ in 0..160 {
            e_od.step += 1;
            e_od.drain_energy();
            e_conserve.step += 1;
            e_conserve.drain_energy();
        }
        assert!(e_od.agents[1].overdrafting, "PushHard enters overdraft on empty energy");
        assert!(!e_conserve.agents[1].overdrafting, "Conserve never enters overdraft");
        let od_loss = 0.80 - e_od.agents[1].fitness;
        let conserve_loss = 0.80 - e_conserve.agents[1].fitness;
        assert!(
            od_loss > conserve_loss * 2.5 && e_od.agents[1].fitness < e_conserve.agents[1].fitness - 0.005,
            "overdrafting drains fitness faster: od={} (loss={:.4}) conserve={} (loss={:.4})",
            e_od.agents[1].fitness,
            od_loss,
            e_conserve.agents[1].fitness,
            conserve_loss
        );

        // Turning OVERDRAFT off in DevStudio disables overdrafting even on PushHard.
        let mut no_od = TuningSet::default();
        no_od.values.insert("engine.energy.overdraft".into(), 0.0);
        tuning::with_values(&Values::of(&no_od), || {
            e_od.step += 1;
            e_od.drain_energy();
            assert!(!e_od.agents[1].overdrafting, "overdraft=0 disables overdrafting");
        });
    }

    #[test]
    fn live_match_snapshot_and_effort_orders_work() {
        let mut m = LiveMatch::new(with_bench(1), with_bench(2), conditions(21), [true, false]);
        let p_id = m.snapshot().players.iter().find(|p| p.team == 0 && p.position != GK).unwrap().id;
        m.command(0, MatchCommand::Order { player: p_id, order: crate::tactics::PlayerOrder::PushHard }).unwrap();
        let snap1 = m.snapshot();
        let lp1 = snap1.players.iter().find(|p| p.id == p_id).unwrap();
        assert_eq!(lp1.instructions.effort, 1);
        assert!(lp1.energy <= lp1.energy_cap + 1e-5);
        assert!((lp1.energy_cap - energy_cap(lp1.fitness)).abs() < 1e-5);

        m.command(0, MatchCommand::Order { player: p_id, order: crate::tactics::PlayerOrder::ConserveEnergy }).unwrap();
        let snap2 = m.snapshot();
        let lp2 = snap2.players.iter().find(|p| p.id == p_id).unwrap();
        assert_eq!(lp2.instructions.effort, -1);
    }

    #[test]
    fn unpressed_short_passing_defender_advances_instead_of_recycling() {
        let mut s0 = with_bench(1);
        s0.instructions.directness = 20;
        s0.instructions.mentality = 50;
        let mut e = Engine::new(s0, with_bench(2), conditions(17), false);
        e.dead_ball = false;
        e.throw = false;
        e.restart = None;
        e.guard = None;
        e.possession_team = 0;
        e.clock = 60.0;
        e.held_at = 59.5;
        // Clear opponents deep into their own half so the defender has open grass.
        for a in &mut e.agents[11..22] {
            (a.x, a.y) = (68.0, 34.0);
            (a.vx, a.vy) = (0.0, 0.0);
            a.beaten_timer = 0.0;
        }
        // Place only the keeper and one back-line partner nearby; park others far away.
        for a in &mut e.agents[..11] {
            (a.x, a.y) = (80.0, 62.0);
            (a.vx, a.vy) = (0.0, 0.0);
        }
        (e.agents[0].x, e.agents[0].y) = (4.0, 34.0); // GK behind
        (e.agents[1].x, e.agents[1].y) = (22.0, 12.0); // LB carrier
        (e.agents[2].x, e.agents[2].y) = (18.0, 18.0); // CB partner slightly behind
        e.agents[1].behaviour.short = 1.2;
        e.agents[1].behaviour.dribble = 1.0;
        e.ball = Ball::Held(1);
        (e.bx, e.by) = (22.0, 12.0);
        e.dribble_target = None;
        // Over multiple seeds, an unpressed defender with 20+ m of open grass
        // should step or carry forward rather than pass backwards to his CB or GK.
        let mut back_passes = 0;
        let mut carries = 0;
        for seed in 1..=20u64 {
            e.cond.seed = seed;
            e.rng = Rng::new(seed);
            e.ball = Ball::Held(1);
            (e.bx, e.by) = (22.0, 12.0);
            e.dribble_target = None;
            e.decide(1);
            match e.ball {
                Ball::Free => back_passes += 1,
                Ball::Held(1) => {
                    if e.dribble_target.is_some_and(|(tx, _)| tx > 28.0) {
                        carries += 1;
                    }
                }
                _ => {}
            }
        }
        assert!(carries > back_passes, "expected open-grass carries ({carries}) to beat short back-passes ({back_passes})");
    }

    /// Real moves are worth about three times as much 7 m from goal as at
    /// 22 m, and a side defending fears the edge of the box far more than
    /// the side with the ball should count on it.
    #[test]
    fn a_pass_into_the_box_is_worth_the_risk_of_losing_it() {
        let e = Engine::new(with_bench(1), with_bench(2), conditions(17), false);
        let (edge, inside) = ((e.length() - 22.0, 34.0), (e.length() - 7.0, 34.0));
        assert!(e.worth(0, inside) > 3.0 * e.worth(0, edge));
        assert!(e.worth(0, edge) < 0.5 * e.threat(0, edge));
        // Lost from his own third it costs him what his side had, from the
        // final third only what the other side then has.
        assert_eq!(e.pass_stake(0.2), POSS_WORTH());
        assert_eq!(e.pass_stake(0.7), 0.0);
        assert!(e.pass_stake(0.5) < e.pass_stake(0.4));
    }

    #[test]
    fn a_man_looking_up_works_the_ball_on_as_far_as_he_reckons() {
        let mut e = Engine::new(with_bench(1), with_bench(2), conditions(17), false);
        e.dead_ball = false;
        e.throw = false;
        e.restart = None;
        e.guard = None;
        e.possession_team = 0;
        e.clock = 60.0;
        e.held_at = 59.5;
        // Nobody to pass to, and a man in front of him, too far off to press.
        for a in &mut e.agents {
            (a.x, a.y, a.vx, a.vy) = (100.0, 64.0, 0.0, 0.0);
        }
        (e.agents[7].x, e.agents[7].y) = (50.0, 34.0);
        (e.agents[15].x, e.agents[15].y) = (59.0, 34.0);
        let mut steps = Vec::new();
        for seed in 1..=40u64 {
            e.cond.seed = seed;
            e.rng = Rng::new(seed);
            e.ball = Ball::Held(7);
            (e.bx, e.by) = (50.0, 34.0);
            e.dribble_target = None;
            e.decide(7);
            // A run he chose goes much further than this.
            if let (Ball::Held(7), Some((x, _))) = (e.ball, e.dribble_target) {
                if x < 55.0 {
                    steps.push(x - 50.0);
                }
            }
        }
        assert!(!steps.is_empty(), "he never took another look");
        assert!(steps.iter().all(|s| (s - HOLD_DRIFT()).abs() < 0.01), "{steps:?}");
    }

    #[test]
    fn attacking_third_carrier_does_not_abort_with_long_back_pass() {
        let mut s0 = with_bench(1);
        s0.instructions.directness = 85;
        s0.instructions.mentality = 55;
        let mut e = Engine::new(s0, with_bench(2), conditions(23), false);
        e.dead_ball = false;
        e.throw = false;
        e.restart = None;
        e.guard = None;
        e.possession_team = 0;
        e.clock = 120.0;
        e.held_at = 119.4;
        for a in &mut e.agents[..11] {
            (a.x, a.y) = (30.0, 62.0);
            (a.vx, a.vy) = (0.0, 0.0);
        }
        for a in &mut e.agents[11..22] {
            (a.x, a.y) = (98.0, 62.0);
            (a.vx, a.vy) = (0.0, 0.0);
            a.beaten_timer = 0.0;
        }
        (e.agents[0].x, e.agents[0].y) = (8.0, 34.0);
        (e.agents[1].x, e.agents[1].y) = (56.0, 12.0); // LB 36 m behind
        (e.agents[6].x, e.agents[6].y) = (80.0, 20.0); // CM short support
        (e.agents[8].x, e.agents[8].y) = (91.0, 10.0); // LW wide in final third
        (e.agents[10].x, e.agents[10].y) = (94.0, 32.0); // ST in box
        (e.agents[11].x, e.agents[11].y) = (103.0, 34.0); // opp GK
        (e.agents[12].x, e.agents[12].y) = (92.8, 11.5); // pressing FB ~2.3 m away
        e.agents[8].behaviour.risk = 1.3;
        let mut long_back = 0;
        for seed in 1..=20u64 {
            e.cond.seed = seed;
            e.rng = Rng::new(seed);
            e.ball = Ball::Held(8);
            (e.bx, e.by) = (91.0, 10.0);
            e.dribble_target = None;
            e.decide(8);
            if e.kick.to == Some(1) && e.ball == Ball::Free {
                long_back += 1;
            }
        }
        assert!(long_back <= 2, "expected final-third winger not to abort with 35 m back-passes (got {long_back}/20)");
    }

    #[test]
    fn penalty_shootout_stops_on_mathematical_elimination_and_reduces_to_equate() {
        for seed in 1..=200u64 {
            let mut e = Engine::new(with_bench(1), with_bench(2), conditions(seed), false);
            // Send off 3 away players so reduce-to-equate must cap both sides to 8 takers.
            for idx in [18, 19, 20] {
                e.agents[idx].on_pitch = false;
            }
            let (h, a) = e.penalty_shootout();
            assert_ne!(h, a, "shootout must produce a winner (seed {seed})");
            // Within the first 5 rounds, impossible scores like 5-0, 5-1, 5-2, 4-0, 0-5, 1-5, 2-5, 0-4
            // cannot occur once a side is mathematically eliminated.
            if h <= 5 && a <= 5 {
                let (hi, lo) = (h.max(a), h.min(a));
                assert!(
                    !(hi == 5 && lo <= 2) && !(hi == 4 && lo == 0),
                    "impossible shootout score {h}-{a} on seed {seed}"
                );
            }
        }
    }

    #[test]
    fn time_up_waits_for_pending_penalty_restart() {
        let mut e = Engine::new(with_bench(1), with_bench(2), conditions(7), false);
        e.period_length = 45.0 * 60.0;
        e.stoppage = 60.0;
        e.period_clock = e.period_length + e.stoppage + 5.0;
        e.shot = None;
        e.restart = None;
        assert!(e.time_up());
        e.penalty(0);
        assert_eq!(e.restart.as_ref().map(|r| r.kind), Some(RestartKind::Penalty));
        e.period_clock = e.period_length + e.stoppage + 5.0;
        assert!(!e.time_up(), "period must not end while an awarded penalty is waiting to be taken");
    }
}
