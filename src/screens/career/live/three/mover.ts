import * as T from "three";
import type { Act, Guide, Reach } from "./actions";
import { ARM, extendHeader, footOf, hipHeight, LEG, newFoot, plantLeg, Pose, SOLE, TOE, TRUNK, wear, type Motion } from "./capture";
import { ease } from "./motion";
import { shapeTackle } from "./tackles";
import type { Duel } from "./duels";

// Carries one player across the pitch on recorded strides. The match track
// says where and how fast; the recordings say what a body does at that pace
// and in that direction. Boots that bear weight stay where they landed.

const { clamp, lerp } = T.MathUtils;
const { sin, cos, PI } = Math;
const wrap = (a: number) => Math.atan2(sin(a), cos(a));

/** Cycles from slow to fast, with the pace in metres a second that each was recorded at. */
const AHEAD = [
  [["stroll", 1.04], ["walk", 1.49], ["jog", 2.45], ["run", 3.23], ["quick", 5], ["sprint", 8]],
  [["stroll", 1.04], ["walk2", 1.49], ["jog2", 2.5], ["run2", 3.2], ["quick2", 5], ["sprint2", 8]],
] as const;
const BACK = [["back", 1.3], ["backjog", 2.6]] as const;
const SIDE = [["side", 1.25], ["skip", 2.4]] as const;
/** Keepers stay lower, on their toes. */
const GUARD = [["side", 1.1], ["shuffle", 2.4]] as const;
const STANDS = ["stand", "stand2", "stand3", "stand4"] as const;

const other = new Pose(),
  family = new Pose();

/** Blend the two recordings either side of a pace. Returns the metres one cycle covers. */
function atPace(motion: Motion, ladder: readonly (readonly [string, number])[], pace: number, phase: number, out: Pose) {
  let k = 0;
  while (k < ladder.length - 2 && pace > ladder[k + 1][1]) k++;
  const [a, slow] = ladder[k],
    [b, fast] = ladder[k + 1];
  let u = clamp((pace - slow) / (fast - slow), 0, 1);
  // People break from a walk into a run; few hold the pace in between.
  if (a.startsWith("walk")) u = ease((u - 0.25) / 0.5);
  out.read(motion[a], phase);
  if (u > 0) out.mix(other.read(motion[b], phase), u);
  return lerp(motion[a].length, motion[b].length, u);
}

export interface Stride {
  x: number;
  z: number;
  /** Which way the player faces; the travel may differ. */
  yaw: number;
  speed: number;
  vx: number;
  vz: number;
  ax: number;
  az: number;
  /** Place in the stride: the left boot lands at 0, the right at 0.5. */
  phase: number;
  /** Metres one full cycle covers in the match. */
  length: number;
  /** Small steps on the spot while turning, 0 to 1. */
  pivot: number;
  /** Knees bent and arms ready, 0 to 1. */
  ready: number;
  /** The keeper's split step, knee compression and signed step across goal. */
  keeper?: { spring: number; load: number; step: number };
  /** Turns of the chest and head towards the play, and the head's lift to a high ball. */
  watch: number;
  gaze: number;
  nod: number;
  tired: number;
  /** Whole-body actions under way, the latest last. */
  acts: Act[];
  /** The ball at the left and the right boot. */
  reaches?: Reach[];
  /** Possession, including a pause with the ball underfoot. */
  carry?: number;
  /** Signed shoulder pressure, short defensive steps and a recorded evasion. */
  contest?: { shoulder: number; jockey: number; runner?: Duel };
  /** The middle of the ball, for the boots to keep out of it between touches. */
  ball?: T.Vector3;
  time: number;
  dt: number;
  reset: boolean;
}

/** Follows a value the way a body does, without a jerk at either end. */
class Spring {
  value = 0;
  private speed = 0;

  to(target: number, rate: number, dt: number, reset: boolean) {
    if (reset) {
      this.speed = 0;
      return (this.value = target);
    }
    const gap = this.value - target;
    const pull = (this.speed + rate * gap) * dt;
    const keep = Math.exp(-rate * dt);
    this.speed = (this.speed - rate * pull) * keep;
    return (this.value = target + (gap + pull) * keep);
  }
}

export class Mover {
  readonly pose = new Pose();
  readonly root = new T.Vector3();
  readonly turn = new T.Quaternion();
  /** The body's own heading, with the hips turned towards the travel. */
  heading = 0;
  private readonly boots = [new Boot(), new Boot()];
  private family = 0;
  private weights = [1, 0, 0];
  private readonly hips = new Spring();
  private readonly leanX = new Spring();
  private readonly leanZ = new Spring();
  private side = 1;
  private crouch = 0;
  private readonly drop = new Spring();
  private readonly pace = new Spring();
  private readonly poise = new Spring();
  private readonly set: 0 | 1;
  private readonly stand: string;
  private readonly flip: boolean;

  constructor(
    private motion: Motion,
    private scale: number,
    private leg: number,
    seed: number,
    private keeper: boolean,
  ) {
    this.set = (seed & 1) as 0 | 1;
    this.stand = STANDS[(seed >>> 1) & 3];
    this.flip = !!((seed >>> 3) & 1);
  }

  /** Metres one cycle would naturally cover at this pace, given how the last frame moved.
   * `short`: how much a cut or a check shortens a step forward. */
  strideLength(speed: number, short = 1) {
    const [a, s, b] = this.weights;
    const ladder = AHEAD[this.set];
    let k = 0;
    while (k < ladder.length - 2 && speed > ladder[k + 1][1]) k++;
    const metres = (j: number) => this.motion[ladder[j][0]].length;
    const u = Math.max(0, (speed - ladder[k][1]) / (ladder[k + 1][1] - ladder[k][1]));
    // Beyond the fastest recording, both the reach and the rhythm grow a little.
    const ahead = metres(k) + (metres(k + 1) - metres(k)) * Math.min(1, u) * (1 + 0.5 * Math.max(0, u - 1));
    return a * ahead * short + s * (0.66 + 0.125 * speed) + b * (0.72 + 0.34 * speed);
  }

  /** Work out this moment's body and where its boots go. */
  stride(s: Stride) {
    const { speed, dt, reset, phase, yaw } = s;
    const damp = (a: number, b: number, rate: number) => (reset ? b : lerp(a, b, 1 - Math.exp(-dt * rate)));
    const across = s.vx * cos(yaw) - s.vz * sin(yaw),
      forward = s.vx * sin(yaw) + s.vz * cos(yaw);
    const moving = ease((speed - 0.12) / 0.6);
    const angle = Math.hypot(across, forward) > 0.15 ? Math.atan2(across, forward) : 0;
    const off = Math.abs(angle);
    if (speed > 0.35 || reset) {
      // A runner turns the hips and goes. Side steps and steps back are for
      // slower moments. Each choice holds until the direction clearly changes.
      const wide = 1.08 + (this.family === 0 ? 0.22 : 0) + 0.75 * ease((speed - 2.6) / 0.9);
      const behind = 2.12 - (this.family === 2 ? 0.22 : 0) + 0.5 * ease((speed - 3.3) / 0.8);
      const shuffling = this.keeper && s.ready > 0.4 && speed < 4.6 && Math.abs(across) > 1.2 * Math.abs(forward);
      this.family = shuffling ? 1 : off < wide ? 0 : off > behind ? 2 : 1;
      if (this.family === 1 || reset) this.side = Math.sign(across) || 1;
    }
    let total = 0;
    for (let k = 0; k < 3; k++) total += this.weights[k] = damp(this.weights[k], Number(k === this.family), 9);
    for (let k = 0; k < 3; k++) this.weights[k] /= total;
    const wanted = this.family === 0 ? clamp(angle, -1.3, 1.3) : this.family === 2 ? wrap(angle - PI) : wrap(angle - (this.side * PI) / 2);
    const hipTurn = this.hips.to(wanted * moving, 14, dt, reset);

    const { pose, motion, weights } = this;
    let length = 0,
      sum = 0;
    const add = (w: number, metres: number) => {
      sum += w;
      if (sum === w) pose.copy(family);
      else pose.mix(family, w / sum);
      length += w * metres;
    };
    // The arms and back take a moment to change from a walk to a run.
    const pace = this.pace.to(speed, 13, dt, reset);
    if (weights[0] > 0.004) add(weights[0], atPace(motion, AHEAD[this.set], pace, phase, family));
    if (weights[1] > 0.004) {
      const metres = atPace(motion, this.keeper ? GUARD : SIDE, pace, phase, family);
      if (this.side < 0) family.mirror();
      add(weights[1], metres);
    }
    if (weights[2] > 0.004) add(weights[2], atPace(motion, BACK, pace, phase, family));
    length = (length / sum) * this.scale * this.leg;

    // Standing: each player has a stance of their own and shifts about in it.
    const still = (1 - moving) * (1 - 0.8 * s.pivot);
    if (still > 0) {
      const beat = s.time * 0.11 + (this.set + Number(this.flip)) * 0.29;
      family.read(motion[this.stand], beat);
      if (this.flip) family.mirror();
      pose.mix(family, still);
    }
    const poised = clamp(this.poise.to(s.ready * (1 - (this.keeper ? 0.2 : 0.7) * ease(Math.hypot(s.ax, s.az) / 5)), 12, dt, reset), 0, 1);
    if (poised > 0.002) {
      family.read(motion.ready, s.time * 0.13 + 0.4 * this.set);
      if (this.flip) family.mirror();
      // Keep the chest forward and feet apart, retaining a little of the
      // recorded weight transfer while waiting for the shot.
      if (this.keeper) family.mix(other.read(motion.guard, 0), 0.82);
      // On the move only the upper body keeps the guard; the legs have work to do.
      const legs = poised * still;
      const w = poised * 0.45;
      other.copy(pose).mix(family, legs);
      for (const j of [...TRUNK, ...ARM.left, ...ARM.right]) blend(pose, family, j, w * (1 - legs));
      const { hips, feet } = other;
      pose.mix(family, legs);
      pose.hips.set(hips);
      pose.feet.set(feet);
    }
    this.crouch = poised * (1 - still) * (this.keeper ? 0.08 : 0.035);
    const set = s.keeper;
    if (set) {
      this.crouch += 0.071 * set.load;
      pose.hips[0] += 0.068 * set.step;
      pose.bend(TRUNK[0], 0.09 * set.load, 0, -0.105 * set.step);
    }

    // The hips face the travel and the chest keeps watching the play.
    let heading = yaw + hipTurn;
    const twist = clamp(-hipTurn, -0.95, 0.95);
    // Dribbling shortens the arm drive and opens the elbows for balance.
    // Blend over the run so the shoulders don't jerk on each separate tap.
    const control = s.carry ?? 0;
    const carry = control * ease((speed - 1.1) / 2);
    const close = control * (1 - ease((pace - 2) / 2.4));
    if (control) {
      const swing = 0.14 * carry * cos(2 * PI * (phase + 0.04));
      const spread = 0.13 * control + 0.05 * close * still;
      pose.bend(ARM.left[1], -swing, 0, spread);
      pose.bend(ARM.right[1], swing, 0, -spread);
    }
    const stoop = 0.09 * s.tired + 0.055 * carry;
    pose.bend(TRUNK[0], 0.6 * stoop, 0.4 * twist + 0.3 * s.watch);
    pose.bend(TRUNK[1], 0.6 * stoop, 0.45 * twist + 0.55 * s.watch);
    if (close) {
      // A short check on the ball isn't a return to an upright idle.
      // Stay on soft knees and carry the chest over the toes. Correct
      // only pitch, leaving the walk's shoulder turn and weight shift.
      this.crouch += 0.038 * close * still;
      pose.hips[2] *= 1 - 0.8 * close * still;
      q.fromArray(pose.turns).multiply(joined.fromArray(pose.turns, TRUNK[0] * 4));
      joint.set(0, 1, 0).applyQuaternion(q);
      const pitch = Math.atan2(joint.z, joint.y);
      pose.bend(TRUNK[0], (0.145 + 0.06 * s.tired - pitch) * 0.68 * close);
    }
    // The people in the recordings watched the floor ahead of them. Players keep
    // their eyes on the game: the head comes up to wherever they look.
    q.fromArray(pose.turns);
    for (const j of TRUNK) q.multiply(joined.fromArray(pose.turns, j * 4));
    const lifted = 0.75 * clamp(s.nod - Math.asin(clamp(joint.set(0, 0, 1).applyQuaternion(q).y, -1, 1)), -0.5, 0.9);
    pose.bend(TRUNK[2], -0.5 * stoop - 0.4 * lifted, 0.38 * s.gaze);
    pose.bend(TRUNK[3], -0.4 * stoop - 0.6 * lifted, 0.55 * s.gaze);

    // Stay on the balls of the feet when containing a stationary runner.
    // Under pressure the carrier turns the near shoulder, never both arms.
    const { shoulder = 0, jockey = 0, runner } = s.contest ?? {};
    const beat = 2 * PI * (s.time * 1.38 + this.set * 0.33 + Number(this.flip) * 0.2);
    const shuffle = still * jockey;
    const ride = runner && !runner.fall ? runner.weight : 0;
    const brace = shoulder + (runner?.side ?? 0) * ride * 0.68;
    if (brace || jockey) {
      this.crouch += 0.058 * jockey + 0.032 * Math.abs(shoulder);
      pose.hips[0] += 0.046 * shuffle * sin(beat);
      pose.bend(TRUNK[0], 0.09 * jockey, -0.22 * brace, 0.095 * brace);
      pose.bend(TRUNK[2], 0, 0.14 * brace);
      for (const side of [-1, 1]) {
        const arm = side > 0 ? ARM.left : ARM.right;
        const near = Math.max(0, side * brace);
        pose.bend(arm[1], -0.19 * near, 0, side * (0.25 * near + 0.1 * jockey + 0.14 * ride));
        pose.bend(arm[2], -0.32 * near);
      }
    }
    if (runner && !runner.fall) {
      pose.hips[1] -= runner.sink;
      pose.bend(TRUNK[1], 0, runner.twist, runner.roll * 0.55);
    }

    // A whole-body action takes over from the stride and hands back to it.
    let tackle: Act | undefined, tackleWeight = 0;
    let free = 1,
      lift = (set?.spring ?? 0) * 0.035 * this.scale,
      guide: Guide | undefined,
      guided = 0;
    for (const act of s.acts) {
      const { weight: w } = act;
      if (w <= 0) continue;
      family.read(act.clip, act.at);
      if (act.also && act.blend) family.mix(other.read(act.also, act.at), act.blend);
      if (act.flight) {
        // Apply the arc before solving either leg, even on a jump that
        // falls short of the height in the original recording.
        family.hips[1] = act.flight.height;
        family.feet.fill(0);
        extendHeader(family, act.clip === motion.headRun, act.flight.reach);
      } else if (act.clip === motion.headRun) {
        // This take has no recorded support during the push and landing.
        // Pin the loaded boot, then catch the weight on the opposite one.
        const { off, land } = act.clip.marks;
        if (act.at >= off - 0.14 && act.at < off) family.feet[0] = 1;
        if (act.at >= land && act.at < land + 0.16) family.feet[1] = 1;
      }
      if (this.keeper && act.clip === motion.spread) {
        // Sink onto the bent knee and drop the extended boot with the hips.
        const { hit } = act.clip.marks;
        family.hips[1] -= 0.215 * ease(act.at / hit) * (1 - ease((act.at - hit - 0.27) / 0.34));
      }
      if (act.dive) {
        // Before mirroring, the left side leads. The trailing knee folds
        // in flight and the top shoulder rolls over a secured ball.
        const { stretch, tuck } = act.dive;
        // Compress over the push-off foot. A low collapse stays lower
        // throughout instead of rising as high as the jumping take.
        const load = ease((act.at - 0.08) / 0.17) * (1 - ease((act.at - 0.27) / 0.18));
        const low = act.clip === motion.dive0 ? 1 - (act.blend ?? 0) : 0;
        family.hips[1] -= load * (0.115 + 0.13 * low);
        family.bend(LEG.right[0], -0.2 * stretch - 0.26 * tuck);
        family.bend(LEG.right[1], 0.42 * stretch + 0.33 * tuck);
        family.bend(TRUNK[0], 0.13 * tuck, 0.21 * tuck);
        family.bend(TRUNK[2], 0.24 * tuck);
      }
      if (act.tackle) {
        tackle = act;
        tackleWeight = w;
        if (act.tackle.kind === "poke") {
          const age = act.at - act.clip.marks.hit;
          family.mix(other.read(motion.block, motion.block.marks.hit + age), 0.56);
        }
        if (act.tackle.kind === "jab") family.mix(other.read(motion.ready, 0), 0.45);
        shapeTackle(family, act.tackle);
      } else tackleWeight *= 1 - w;
      if (act.placed) family.hips[0] = family.hips[2] = 0;
      if (act.mirror) family.mirror();
      pose.mix(family, w);
      heading += wrap(act.yaw - heading) * w;
      free *= 1 - w;
      lift += (act.lift - lift) * w;
      guide = act.guide ?? guide;
      guided = act.guide ? act.guide.weight * w : guided * (1 - w);
      if (act.twist) {
        pose.bend(TRUNK[0], 0, 0.45 * act.twist * w);
        pose.bend(TRUNK[1], 0, 0.55 * act.twist * w);
      }
    }
    this.heading = heading;

    // Lean into starts, stops and turns, as the push on the grass demands.
    const push = Math.min(1, 4.6 / Math.max(0.01, Math.hypot(s.ax, s.az)));
    // At walking pace the next foot placement handles most acceleration.
    // Keep some sideways bank on cuts, but avoid rocking the whole body
    // around the ankles every time the carrier takes a step and checks.
    const bank = 0.56 * moving * free * (1 - 0.55 * close);
    const ax = this.leanX.to((s.ax * push) / 9.8, 11, dt, reset) * bank,
      az = this.leanZ.to((s.az * push) / 9.8, 11, dt, reset) * bank;
    const check = (ax * sin(yaw) + az * cos(yaw)) * 0.8 * close;
    const tiltX = ax - check * sin(yaw),
      tiltZ = az - check * cos(yaw);

    const h = this.heading;
    const { hips } = pose;
    const up = (hipHeight(hips[1], this.leg) - this.crouch * free) * this.scale + lift;
    this.root.set(
      s.x + (cos(h) * hips[0] + sin(h) * hips[2]) * this.scale + tiltX * up,
      up * (1 - 0.5 * (tiltX * tiltX + tiltZ * tiltZ)),
      s.z + (cos(h) * hips[2] - sin(h) * hips[0]) * this.scale + tiltZ * up,
    );
    this.turn.setFromAxisAngle(UP, h).multiply(q.fromArray(pose.turns, 0));
    const tilt = Math.hypot(tiltX, tiltZ);
    if (tilt > 1e-4) this.turn.premultiply(q.setFromAxisAngle(axis.set(tiltZ / tilt, 0, -tiltX / tilt), tilt));

    const ux = speed > 0.05 ? s.vx / Math.hypot(s.vx, s.vz || 1e-9) : 0,
      uz = speed > 0.05 ? s.vz / Math.hypot(s.vx || 1e-9, s.vz) : 0;
    // A stretched stride turns into a lunge, so a longer one is mostly time in the air.
    const warp = clamp(s.length / length, 0.25, 1.1) - 1;
    for (const side of [1, -1]) {
      const boot = this.boot(side);
      footOf(pose, side, this.leg, foot);
      boot.want.copy(foot.ankle).multiplyScalar(this.scale).applyAxisAngle(UP, h);
      boot.ball.copy(foot.toe).multiplyScalar(this.scale).applyAxisAngle(UP, h);
      const raise = Math.max(0, lift);
      const step = set ? Math.max(0, side * set.step) * free : 0;
      if (step) {
        for (const p of [boot.want, boot.ball]) {
          p.x += side * cos(h) * 0.12 * step;
          p.z -= side * sin(h) * 0.12 * step;
          p.y += 0.052 * step;
        }
      }
      // A leg in the air goes with the lean of the body; one on the grass stays under it.
      const airy = 0.85 * ease((boot.want.y - 0.13 * this.scale) / (0.26 * this.scale));
      const leanX = tiltX * up * airy,
        leanZ = tiltZ * up * airy;
      boot.want.y += raise;
      boot.ball.y += raise;
      // Longer or shorter strides than the recording's, along the travel.
      const along = (boot.want.x * ux + boot.want.z * uz) * warp * (1 - still) * free;
      for (const p of [boot.want, boot.ball]) {
        p.x += s.x + leanX + ux * along;
        p.z += s.z + leanZ + uz * along;
      }
      boot.turn.setFromAxisAngle(UP, h).multiply(foot.turn);
      boot.flex.fromArray(pose.turns, (side === 1 ? LEFT : RIGHT)[3] * 4);
      if (guide && guided > 0 && guide.side === side) {
        const turn = guide.angle * guided;
        for (const p of [boot.want, boot.ball]) {
          const x = p.x - guide.x,
            z = p.z - guide.z;
          p.x = guide.x + x * cos(turn) + z * sin(turn) + guide.dx * guided;
          p.z = guide.z + z * cos(turn) - x * sin(turn) + guide.dz * guided;
          p.y += guide.dy * guided;
        }
        const low = 0.92 * SOLE * this.scale - boot.want.y;
        if (low > 0) boot.want.y += low;
        boot.turn.premultiply(q.setFromAxisAngle(UP, turn));
      }
      const reach = s.reaches?.[side === 1 ? 0 : 1];
      const touch = (reach?.weight ?? 0) * free;
      if (reach && touch > 0) {
        // Open or close the boot and bring its own spot onto the ball.
        q.setFromAxisAngle(UP, h + side * reach.open);
        foot.ankle.set(-side * reach.inside, reach.up, reach.ahead).multiplyScalar(this.scale).applyQuaternion(q);
        if (reach.pitch) q.multiply(joined.setFromAxisAngle(axis.set(1, 0, 0), reach.pitch));
        boot.turn.slerp(q, touch);
        foot.toe.set(reach.x, reach.y, reach.z).sub(foot.ankle).sub(boot.want).multiplyScalar(touch);
        boot.want.add(foot.toe);
        boot.ball.copy(KNUCKLE).multiplyScalar(this.scale).applyQuaternion(boot.turn).add(boot.want);
      }
      const dodge = runner?.side === side ? ride : 0;
      const shift = Math.max(0, -side * sin(beat)) ** 2 * shuffle;
      const change = (1 - touch) * free;
      if (shift || dodge) {
        const check = runner?.kind === "check";
        const lift = runner?.kind === "skip" ? 0.19 : check ? 0.05 : 0.1;
        const across = side * (0.063 * shift + 0.055 * dodge) * change;
        const forward = (check ? -0.14 : 0.09) * dodge * change;
        for (const p of [boot.want, boot.ball]) {
          p.x += cos(h) * across + sin(h) * forward;
          p.z += cos(h) * forward - sin(h) * across;
          p.y += (0.048 * shift + lift * dodge) * change;
        }
      }
      const lead = side === (tackle?.mirror ? 1 : -1);
      const strike = tackle?.tackle && lead ? tackleWeight * tackle.tackle.weight : 0;
      const stepIn = tackle?.tackle;
      let planted = 0;
      if (tackle && stepIn && (stepIn.kind === "lunge" || stepIn.kind === "poke")) {
        const lunge = stepIn.kind === "lunge";
        const load = (lead ? stepIn.land : stepIn.plant) * tackleWeight;
        planted = load;
        if (load) {
          // The long reach take has a flight phase. Shorten the rear
          // stride and roll off its toes before the front boot lands.
          const pitch = lead ? 0 : lunge ? 0.58 : 0.32;
          const ahead = lead ? 0.25 : lunge ? -0.39 : -0.23;
          const age = tackle.at - tackle.clip.marks.hit;
          const plantTime = lead ? 0 : clamp(age, -0.115, 0.035);
          const across = side * 0.17;
          const y = SOLE * cos(pitch) + 0.176 * sin(pitch);
          joint.set(s.x - s.vx * plantTime + (cos(h) * across + sin(h) * ahead) * this.scale, y * this.scale,
            s.z - s.vz * plantTime + (cos(h) * ahead - sin(h) * across) * this.scale);
          boot.want.lerp(joint, load);
          q.setFromAxisAngle(UP, h).multiply(joined.setFromAxisAngle(axis.set(1, 0, 0), pitch));
          boot.turn.slerp(q, load);
          boot.ball.copy(KNUCKLE).multiplyScalar(this.scale).applyQuaternion(boot.turn).add(boot.want);
        }
      }
      if (strike && tackle?.tackle) {
        // The take supplies the knee plane. Swing the ankle low enough for
        // a rolling ball, presenting the instep for a block or hook.
        const step = tackle.tackle;
        const span = this.scale * (0.35 + 0.65 * this.leg);
        const open = step.open;
        const x = side * (step.x * span - 0.15 * this.scale * sin(open));
        const z = step.z * span - (0.27 - 0.07 * open) * this.scale;
        joint.set(s.x + cos(h) * x + sin(h) * z, (SOLE + (step.down ? 0.036 : 0.016) + step.rise) * this.scale,
          s.z + cos(h) * z - sin(h) * x);
        boot.want.lerp(joint, strike);
        boot.turn.slerp(q.setFromAxisAngle(UP, h + side * open), strike);
        boot.ball.copy(KNUCKLE).multiplyScalar(this.scale).applyQuaternion(boot.turn).add(boot.want);
      }
      if (s.ball && touch < 1) boot.avoid(s.ball, side, h, this.scale, (1 - touch) * (1 - strike));
      const standing = pose.feet[side === 1 ? 0 : 1] > 0.5 && touch < 0.25 && step < 0.12 &&
        strike < 0.05 && Math.max(shift, dodge) * change < 0.12 && (!set || set.spring * free < 0.1);
      boot.settle(standing, h, this.scale, dt, reset, still * free * Number(this.boot(-side).planted), carry * free, Math.max(planted, strike));
    }
    // Sink a little when a planted boot would otherwise be out of reach.
    let drop = 0;
    for (const side of [1, -1]) {
      const boot = this.boot(side);
      joint.set(side * 0.1114, -0.018, 0).multiplyScalar(this.scale).applyQuaternion(this.turn).add(this.root).sub(boot.want);
      const most = 0.87 * 0.988 * this.leg * this.scale;
      const flat = Math.min(joint.x * joint.x + joint.z * joint.z, 0.9 * most * most);
      drop = Math.max(drop, (joint.y - Math.sqrt(most * most - flat)) * boot.hold);
    }
    // Knees give and recover; the hips never jerk.
    drop = Math.min(drop, 0.16);
    this.root.y -= this.drop.to(drop, 26, dt, reset);
  }

  boot(side: number) {
    return this.boots[side === 1 ? 0 : 1];
  }

  /** Put the hips and trunk on the rig. */
  wearBody(bones: T.Bone[], weight: number) {
    if (weight <= 0) return;
    bones[0].position.lerp(this.root, weight);
    bones[0].quaternion.slerp(this.turn, weight);
    wear(this.pose, bones, TRUNK, weight);
    wear(this.pose, bones, [ARM.right[0], ARM.left[0]], weight);
  }

  /** Put one leg on the rig, its boot on the spot this stride gives it. */
  wearLeg(bones: T.Bone[], side: number, weight: number) {
    if (weight <= 0) return;
    const at = side === 1 ? 9 : 3;
    const hip = bones[at],
      shin = bones[at + 1],
      ankle = bones[at + 2],
      toe = bones[side === 1 ? 21 : 20];
    const legs = [hip, shin, ankle, toe];
    legs.forEach((b, k) => before[k].copy(b.quaternion));
    const boot = this.boot(side);
    const joints = side === 1 ? LEFT : RIGHT;
    wear(this.pose, bones, joints);
    plantLeg(bones[0], hip, shin, ankle, boot.want, boot.turn);
    if (weight < 1) legs.forEach((b, k) => b.quaternion.copy(before[k].slerp(b.quaternion, weight)));
  }

  wearArm(bones: T.Bone[], side: number, weight: number) {
    wear(this.pose, bones, (side === 1 ? ARM.left : ARM.right).slice(1), weight);
  }
}

const UP = new T.Vector3(0, 1, 0);
const RIGHT = [13, 14, 15, 19],
  LEFT = [16, 17, 18, 20];
const q = new T.Quaternion(),
  joined = new T.Quaternion(),
  axis = new T.Vector3(),
  joint = new T.Vector3(),
  foot = newFoot(),
  before = Array.from({ length: 4 }, () => new T.Quaternion());

const one = new T.Quaternion(),
  two = new T.Quaternion();
function blend(a: Pose, b: Pose, j: number, w: number) {
  one.fromArray(a.turns, j * 4).slerp(two.fromArray(b.turns, j * 4), w).toArray(a.turns, j * 4);
}

/** One boot: where the stride wants it, and the spot on the grass it is holding. */
class Boot {
  /** The ankle, the ball of the foot, and the way the boot points, all in pitch space. */
  readonly want = new T.Vector3();
  readonly ball = new T.Vector3();
  readonly turn = new T.Quaternion();
  /** The bend of the toes against the rest of the boot. */
  readonly flex = new T.Quaternion();
  /** How much the boot is bearing weight on one spot, 0 to 1. */
  hold = 0;
  private down = false;
  private x = 0;
  private z = 0;
  private yaw = 0;
  private dx = 0;
  private dz = 0;
  private dyaw = 0;
  private lift = 0;

  get planted() {
    return this.down;
  }

  /** Pass beside the ball rather than through it. */
  avoid(at: T.Vector3, side: number, heading: number, scale: number, weight: number) {
    const { want } = this;
    const up = want.y - 0.045 * scale - at.y;
    const room = 0.168 ** 2 - up * up;
    if (room <= 0) return;
    joint.set(0, 0, 1).applyQuaternion(this.turn);
    const flat = Math.hypot(joint.x, joint.z) || 1;
    const ux = joint.x / flat,
      uz = joint.z / flat;
    const dx = want.x - at.x,
      dz = want.z - at.z;
    // The nearest part of the boot, between the heel and the toecap.
    const along = clamp(-(dx * ux + dz * uz), -0.04 * scale, 0.16 * scale * flat);
    const nx = dx + ux * along,
      nz = dz + uz * along;
    const near = Math.hypot(nx, nz);
    const push = Math.sqrt(room) - near;
    if (push <= 0) return;
    // Mostly sideways, to the boot's own side of the ball.
    const ox = side * cos(heading) * 0.08 + nx,
      oz = -side * sin(heading) * 0.08 + nz;
    const out = Math.hypot(ox, oz) || 1;
    for (const p of [want, this.ball]) {
      p.x += (ox / out) * push * weight;
      p.z += (oz / out) * push * weight;
    }
  }

  /** `rest`: the player has come to a stop, so tidy up a boot left behind. */
  settle(standing: boolean, heading: number, scale: number, dt: number, reset: boolean, rest: number, carry: number, guided: number) {
    if (reset) {
      this.down = false;
      this.dx = this.dz = this.dyaw = this.lift = 0;
      this.hold = Number(standing);
    }
    const { ball, want } = this;
    if (this.down && standing) {
      const x = this.x - ball.x,
        z = this.z - ball.z,
        yaw = wrap(this.yaw - heading);
      // Too far from under the body: step out of it rather than drag the leg.
      if (Math.hypot(x, z) > 0.27 - 0.17 * rest || Math.abs(yaw) > 0.75 - 0.35 * rest) {
        this.down = false;
        this.lift = 1;
      } else {
        this.dx = x;
        this.dz = z;
        this.dyaw = yaw;
      }
    } else if (standing && this.lift < 0.05) {
      // Land where the swing brought the boot, with whatever is left of the last hold.
      this.down = true;
      this.x = ball.x + this.dx;
      this.z = ball.z + this.dz;
      this.yaw = heading + this.dyaw;
    } else this.down = false;
    if (!this.down) {
      // A foot planted wide of the ball rolls off its toes before it
      // swings back in. Release the plant as the weight comes off.
      const keep = Math.exp(-dt * 13 * (1 - carry * this.hold));
      this.dx *= keep;
      this.dz *= keep;
      this.dyaw *= keep;
    }
    this.lift = Math.max(0, this.lift - dt / 0.2);
    this.hold += (Number(this.down) - this.hold) * (reset ? 1 : 1 - Math.exp(-dt * 22));
    // Turn on the ball of the foot, then shift the whole boot to its spot.
    if (this.dyaw) {
      want.sub(ball).applyAxisAngle(UP, this.dyaw).add(ball);
      this.turn.premultiply(q.setFromAxisAngle(UP, this.dyaw));
    }
    want.x += this.dx;
    want.z += this.dz;
    // A guided plant already contains the lift and roll off the toe.
    want.y += 0.06 * sin(PI * this.lift) * (1 - guided);
    // Neither the toes nor the heel go through the turf, and a boot that
    // bears weight stands on it, whatever the length of leg above.
    let low = this.lowest(scale) + want.y;
    if (low > 0) {
      const upright = joint.set(0, 1, 0).applyQuaternion(this.turn).y;
      low *= this.hold * ease((upright - 0.5) / 0.35) * (1 - ease((low - 0.03) / 0.05));
    }
    want.y -= low;
  }

  /** The lowest part of the boot, against its ankle. */
  private lowest(scale: number) {
    let low = Infinity;
    for (const p of STUDS) low = Math.min(low, joint.copy(p).applyQuaternion(this.turn).y);
    for (const p of TOES) low = Math.min(low, joint.copy(p).applyQuaternion(this.flex).add(KNUCKLE).applyQuaternion(this.turn).y);
    return low * scale;
  }
}

// What stands on the turf: the boot from the ankle, and the toes from their own joint.
const STUDS = [-0.024, 0.024].flatMap((x) => [new T.Vector3(x, -SOLE, -0.055), new T.Vector3(x * 1.5, -SOLE, 0.115)]);
const KNUCKLE = new T.Vector3(0, ...TOE),
  TOES = [new T.Vector3(-0.03, -SOLE - TOE[0], 0.045), new T.Vector3(0.03, -SOLE - TOE[0], 0.045), new T.Vector3(0, 0.025, 0.085)];
