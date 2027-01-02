import * as T from "three";
import { shrug } from "../../screens/career/live/three/ik";
import { followPath } from "../../screens/career/live/three/procession";
import { benchPose } from "../../screens/career/live/three/touchlinePose";
import type { Dressed } from "./person";

// One person on a chair, in the press room, the office or the canteen: what
// the hands do, whom he or she looks at, and what the words do to them. Every
// hand goes to a place with a
// turn of its own, so that no two jobs need a way from one to the other.

const { sin, cos, atan2, hypot, max, min, exp, PI } = Math;
const { clamp, lerp, smoothstep } = T.MathUtils;

/** What somebody is here to do. `table` is the manager or whoever came along, `papers` the press officer, and `meal` is lunch in the canteen. */
export type Job = "laptop" | "notes" | "phone" | "camera" | "listen" | "table" | "papers" | "meal";
export type Reaction = "laugh" | "nod" | "shake" | "jolt" | "scribble" | "mutter" | "flash";

/** Seconds that each lasts. */
const lasts: Record<Reaction, number> = { laugh: 2.8, nod: 1.9, shake: 2.2, jolt: 3, scribble: 6, mutter: 3.2, flash: 1.2 };
const swell = (t: number, up: number, down: number) => smoothstep(t, 0, up) * (1 - smoothstep(t, 1 - down, 1));

export interface Chair {
  x: number;
  z: number;
  /** Height of the floor under it, and of its seat above that. */
  floor: number;
  seat: number;
  /** 0 faces +z. */
  yaw: number;
}

/** A hand, in the space of the chair: metres to the left, up from the floor and ahead. */
export interface Hold {
  /** The wrist */
  at: T.Vector3;
  /** Where the fingers point, and where the palm faces. */
  fingers: T.Vector3;
  palm: T.Vector3;
  grip: number;
}
export const hold = (at: [number, number, number], fingers: [number, number, number], palm: [number, number, number], grip: number): Hold => ({
  at: new T.Vector3(...at),
  fingers: new T.Vector3(...fingers),
  palm: new T.Vector3(...palm),
  grip,
});

/** What everybody in the room knows. */
export interface Scene {
  time: number;
  /** The eyes of the manager, or where he goes when he leaves. */
  manager: T.Vector3;
  /** The head of whoever has the word, and is not the manager. */
  asker?: T.Vector3;
  /** How heated the room is: 0 calm to 1 hostile. */
  heat: number;
}

/**
 * Both links of an arm to a wrist at `point`. `pole` is the way the elbow goes, in the space of the collar bone.
 * The elbow is a hinge, as it was when the sleeve was draped, so that its folds stay on the inside of the bend.
 */
function reach(arm: T.Bone, elbow: T.Bone, wrist: T.Bone, point: T.Vector3, pole: T.Vector3) {
  arm.parent!.worldToLocal(goal.copy(point)).sub(arm.position);
  const upper = elbow.position.length() * arm.scale.y,
    lower = wrist.position.length() * arm.scale.y,
    far = clamp(goal.length(), Math.abs(upper - lower) + 0.01, (upper + lower) * 0.998);
  goal.normalize();
  const along = (upper * upper - lower * lower + far * far) / (2 * far);
  Z.copy(pole).addScaledVector(goal, -pole.dot(goal)).normalize();
  Y.copy(goal).multiplyScalar(along).addScaledVector(Z, Math.sqrt(max(0, upper * upper - along * along)));
  X.copy(goal).multiplyScalar(far).sub(Y).normalize(); // the forearm
  Y.normalize();
  const bend = Math.acos(clamp(X.dot(Y), -1, 1));
  Z.copy(X).addScaledVector(Y, -X.dot(Y)).normalize();
  Y.negate();
  X.crossVectors(Y, Z);
  arm.quaternion.setFromRotationMatrix(basis.makeBasis(X, Y, Z));
  elbow.quaternion.setFromAxisAngle(ahead, -bend);
}

const goal = new T.Vector3(),
  ahead = new T.Vector3(1, 0, 0),
  pole = new T.Vector3(),
  X = new T.Vector3(),
  Y = new T.Vector3(),
  Z = new T.Vector3(),
  basis = new T.Matrix4(),
  spot = new T.Vector3(),
  tip = new T.Vector3(),
  aim = new T.Vector3(),
  at = new T.Vector3(),
  handQ = new T.Quaternion(),
  foreQ = new T.Quaternion(),
  twistQ = new T.Quaternion(),
  none = new T.Quaternion(),
  up = new T.Vector3(0, 1, 0),
  down = new T.Vector3(0, -1, 0);

/** The turn of a hand in the space of its chair. In the bind pose the fingers hang down and the thumb points ahead. */
function turnOf({ fingers, palm }: Pick<Hold, "fingers" | "palm">, side: number, out: T.Quaternion) {
  Y.copy(fingers).normalize().negate();
  X.copy(palm).multiplyScalar(-side);
  X.addScaledVector(Y, -X.dot(Y)).normalize();
  Z.crossVectors(X, Y);
  return out.setFromRotationMatrix(basis.makeBasis(X, Y, Z));
}

/** What is on the tray, in the space of the chair and from the height of the table: the middle of the plate, and the glass beside it. */
export const PLATE = { y: 0.03, z: 0.47 },
  GLASS = { x: 0.155, y: 0.065, z: 0.55 };
/** A fork like a pencil, between the thumb and the first finger: its points, and the way from its end to them. In the space of a left hand, and a right hand mirrors x. */
export const FORK = { at: new T.Vector3(-0.071, -0.195, 0.079), way: new T.Vector3(-0.25, -0.85, 0.35).normalize() };
/** One mouthful, in seconds. */
const MOUTHFUL = 5.4;
/** Somebody on his feet: where he is, how far he has walked, and how far he bends over a table, 0 to 1. */
export interface Stride {
  x: number;
  z: number;
  yaw: number;
  distance: number;
  speed: number;
  bent?: number;
}

/** A hand on its way, like a weight on a soft spring: it starts and stops gently. */
class Hand {
  readonly at = new T.Vector3();
  readonly turn = new T.Quaternion();
  grip = 0.2;
  private readonly speed = new T.Vector3();
  private readonly want = new T.Quaternion();
  constructor(readonly side: number) {}
  go(to: Hold, dt: number, quick: number) {
    turnOf(to, this.side, this.want);
    if (dt <= 0) {
      this.at.copy(to.at);
      this.turn.copy(this.want);
      this.grip = to.grip;
      this.speed.setScalar(0);
      return;
    }
    // In small steps, or a slow picture would make the spring jump.
    const steps = Math.ceil(dt / 0.017),
      h = dt / steps;
    for (let k = 0; k < steps; k++) {
      this.speed.addScaledVector(spot.subVectors(to.at, this.at), quick * quick * h).multiplyScalar(1 / (1 + 2 * quick * h));
      this.at.addScaledVector(this.speed, h);
    }
    const share = 1 - exp(-dt * quick * 0.8);
    this.turn.slerp(this.want, share);
    this.grip = lerp(this.grip, to.grip, share);
  }
}

export class Guest {
  private readonly hands = [new Hand(-1), new Hand(1)];
  private doing: { kind: Reaction; from: number; strength: number }[] = [];
  private talks = { from: -9, to: -9 };
  private fresh = true;
  private now = { lean: 0, yaw: 0, body: 0, pitch: 0, joy: 0, upset: 0, raise: 0, talk: 0, work: 0 };
  /** From -1 (cannot stand the manager) to 1 (a friend). */
  warmth = 0;
  /** Wants to ask something. */
  eager = false;
  private since = 0;
  /** Has the word. */
  asking = false;
  /** Joint of the head, and the eyes. */
  readonly head = new T.Vector3();
  /** A number from 0 to 1 that stays theirs. */
  readonly own: number;
  /** Top of the thighs in the space of the chair, where a laptop lies. */
  readonly lap = new T.Vector3();
  /** The hand that writes, holds and goes up, unless a phone is in it: 0 right, 1 left. */
  readonly main: 0 | 1;
  /** How far the microphone is up, for whoever asks. */
  mic = 0;
  /** At a meal: the glass is in the other hand. */
  drinks = false;
  /** At a meal: nobody to talk to, so the eyes stay on the plate. */
  alone = false;
  /** Somebody came over and stands at the table: no more eyes for the plate. */
  met = false;
  /** How far the fork is at the mouth, and the glass. */
  private bite = 0;
  private sip = 0;

  constructor(
    readonly chair: Chair,
    readonly job: Job,
    private readonly body: Dressed,
    own: number,
    /** Height of the table in front, above the floor of the chair. */
    private readonly table = 0.74,
    /** Nobody sits at their left. Neighbours who raise different hands would cross their arms. */
    aisle = true,
  ) {
    this.own = own;
    const left = aisle && (own * 7.3) % 1 < 0.35;
    this.main = job === "phone" ? (left ? 0 : 1) : (job === "laptop" || job === "listen") && left ? 1 : 0;
    body.mesh.position.y = chair.floor;
    const ball = new T.Sphere(new T.Vector3(chair.x, 0.85, chair.z), 1.35);
    body.holds(ball);
  }

  react(kind: Reaction, time: number, after = 0, strength = 1) {
    this.doing = this.doing.filter((d) => d.kind !== kind && d.from + lasts[d.kind] > time);
    this.doing.push({ kind, from: time + after, strength });
  }
  speak(time: number, seconds: number, after = 0) {
    this.talks = { from: time + after, to: time + after + seconds };
  }
  quiet(time: number) {
    this.talks.to = min(this.talks.to, time);
  }
  speaking = (time: number) => time >= this.talks.from && time < this.talks.to;

  /** From the space of the chair to the room. */
  place(p: T.Vector3) {
    const { x, z, yaw, floor } = this.chair,
      [s, c] = [sin(yaw), cos(yaw)];
    return p.set(x + p.x * c + p.z * s, p.y + floor, z - p.x * s + p.z * c);
  }

  step(dt: number, scene: Scene, calm: boolean) {
    const { body, chair, now, job } = this,
      { bones: b, profile, surface } = body,
      { time, heat } = scene,
      ph = this.own * 6.283;
    const jump = this.fresh || calm;
    const near = (from: number, to: number, rate: number) => (jump ? to : lerp(from, to, 1 - exp(-dt * rate)));

    let lean = 0,
      nod = 0,
      shake = 0,
      attention = Number(this.met),
      joy = 0,
      upset = 0,
      scribble = 0,
      mutter = 0,
      shot = 0;
    for (const { kind, from, strength } of this.doing) {
      const s = time - from,
        t = s / lasts[kind];
      if (t <= 0 || t >= 1) continue;
      const w = strength * swell(t, 0.12, 0.3);
      if (kind === "laugh") {
        joy = max(joy, w);
        lean -= 0.1 * w;
        nod += 0.05 * w * sin(s * 11);
        attention = max(attention, w);
      } else if (kind === "nod") nod += w * (0.04 + 0.12 * sin(s * 7.6 + ph) ** 2);
      else if (kind === "shake") {
        shake += 0.2 * w * sin(s * 6.4);
        nod += 0.1 * w;
        upset = max(upset, 0.55 * w);
      } else if (kind === "jolt") {
        const jolt = strength * smoothstep(s, 0, 0.1) * exp(-max(0, s - 0.1) * 3);
        lean -= 0.1 * jolt;
        nod -= 0.12 * jolt;
        attention = max(attention, swell(t, 0.03, 0.4));
      } else if (kind === "scribble") scribble = max(scribble, w);
      else if (kind === "mutter") mutter = max(mutter, w);
      else shot = max(shot, w);
    }

    // The word
    const said = time - this.talks.from,
      talking = this.speaking(time);
    now.talk = near(now.talk, Number(talking), 5);
    const talk = now.talk;
    const holder = this.asking && job !== "table" && job !== "papers";
    this.mic = near(this.mic, Number(holder), 4.5);

    // They do not all go up at the same moment.
    if (!this.eager) this.since = time;
    const wants = this.eager && !this.asking && !talking && time - this.since >= (calm ? 0 : 0.9 * ((ph * 2.3) % 1));
    now.raise = near(now.raise, Number(wants), 6);

    // What they look at: the work, whoever has the word, and a neighbour now and then.
    const slow = time * (0.085 + 0.03 * sin(ph * 5)) + ph * 2.7,
      beat = slow % 1,
      dice = (k: number) => (sin(Math.floor(slow) * 12.9 + k + ph * 78) * 43758.5) % 1;
    const working = job === "laptop" || job === "notes",
      share = lerp(0.62, 0.3, heat);
    if (job === "meal") this.eats(time, talking || attention > 0.5);
    const head = working && Math.abs(dice(1)) < share && beat > 0.2 ? 1 : 0;
    const work = working ? max(scribble, head * (1 - attention)) * (1 - max(this.mic, talk, 0.75 * now.raise)) : job === "papers" ? Number(Math.abs(dice(4)) < 0.45) * (1 - attention) : job === "meal" ? this.looksDown(Math.abs(dice(4)), talk) * (1 - attention) : 0;
    now.work = near(now.work, work, 3);
    const aside = calm ? 0 : max(mutter, Number(Math.abs(dice(2)) < 0.12 && beat > 0.5 && beat < 0.68 && !talking && !this.asking && job !== "camera" && job !== "table"));

    const root = b[0],
      [spine, skull, chest] = [b[1], b[2], b[16]];
    const scale = profile.scale;
    const target = scene.asker && !this.asking && job !== "camera" ? scene.asker : scene.manager;
    const eyes = spot.copy(target);
    const wish = atan2(eyes.x - chair.x, eyes.z - chair.z) - chair.yaw,
      away = hypot(eyes.x - chair.x, eyes.z - chair.z);
    let side = clamp(atan2(sin(wish), cos(wish)), -1.15, 1.15);
    const rise = atan2(eyes.y - chair.floor - (chair.seat + 0.72 * scale), away);
    const whom = dice(3) > 0 ? 1 : -1;
    side = lerp(side, whom * 0.95, aside);
    side = lerp(side, 0.1 * sin(ph * 3), now.work * (1 - aside));
    const down = job === "papers" || job === "table" ? 0.62 : job === "meal" ? 0.5 : job === "laptop" ? 0.56 : 0.66;
    now.yaw = near(now.yaw, side, 5);
    now.body = near(now.body, clamp(side, -0.7, 0.7), 1.6);
    now.pitch = near(now.pitch, lerp(-clamp(rise, -0.3, 0.3), down, now.work), 5.5);

    // Somebody who leans in wants more. Somebody who is bored leans back.
    const posture =
      job === "table" ? 0.2 + 0.05 * sin(time * 0.13) + 0.05 * talk
      : job === "papers" ? 0.16 + 0.07 * now.work
      : job === "meal" ? 0.2 + 0.05 * sin(ph * 2.3) + 0.06 * now.work + 0.07 * this.bite - 0.08 * this.sip - 0.08 * talk + (this.alone ? 0.08 : 0)
      : job === "camera" ? 0.1
      : 0.02 + 0.1 * sin(ph * 2.3) + 0.1 * now.work + 0.11 * heat - 0.05 * max(talk, this.mic);
    now.lean = near(now.lean, posture, 1.7);
    now.joy = near(now.joy, (0.16 + 0.3 * smoothstep(this.warmth, 0.1, 0.9)) * (1 - heat) * smoothstep(this.warmth, -0.5, 0), 1.5);
    now.upset = near(now.upset, 0.62 * smoothstep(-this.warmth, 0.1, 0.9) + 0.12 * heat, 1.5);

    const breath = 0.006 * sin(time * 1.5 + ph);
    root.position.set(chair.x, 0.012 + chair.seat + 0.092 * scale, chair.z);
    root.rotation.set(0, chair.yaw, 0, "YXZ");
    const bent = now.lean + lean;
    spine.rotation.set(0.05 + 0.62 * bent, 0.1 * now.body, 0.02 * sin(ph));
    chest.rotation.set(0.04 + 0.38 * bent + breath, 0.22 * now.body, 0);
    b[17].rotation.set(0, 0, 0);
    skull.rotation.set(
      clamp(now.pitch - (0.09 + bent + breath), -0.62, 0.72) + nod + 0.035 * talk * sin(said * 3.7),
      now.yaw - 0.32 * now.body + shake,
      0.03 * sin(ph) + 0.022 * sin(time * 0.37 + ph) + 0.04 * talk * sin(said * 1.3),
      "XYZ",
    );

    for (const i of [3, 9]) {
      b[i === 3 ? 18 : 19].rotation.set(0, 0, 0);
      b[i === 3 ? 20 : 21].rotation.x = 0;
      for (const k of [0, 1, 2, 3, 4, 5]) b[i + k].rotation.set(0, 0, 0);
    }
    root.updateMatrixWorld(true);
    benchPose(b, profile, 1, calm ? ph : time * 0.4);
    root.updateMatrixWorld(true);
    if (this.fresh) this.measure();
    this.head.set(0, 0.045, 0.05).applyMatrix4(skull.matrixWorld);

    if (this.sip) skull.rotation.x -= 0.2 * this.sip;
    for (const hand of this.hands) this.arm(hand, scene, { jump, dt, talk, said, heat, scribble, shot });
    // The sleeves were sewn for a relaxed hand.
    surface.grip.set(this.hands[0].grip, this.hands[1].grip);

    const pleased = clamp(now.joy + joy, 0, 1),
      sorry = clamp(now.upset + upset, 0, 0.85) * (1 - pleased);
    surface.animate(time, ph, 0, 0, 0, 0, sorry, 0, pleased);
    surface.attend(time, ph, clamp(side - now.yaw, -0.5, 0.5), now.work > 0.5 ? -0.35 : 0.3 * rise);
    this.fresh = false;
  }

  /** Where the lap is, once the legs are in place. */
  private measure() {
    const { bones: b, profile } = this.body,
      { chair } = this;
    const at = new T.Vector3();
    for (const i of [3, 9]) at.add(spot.setFromMatrixPosition(b[i].matrixWorld).multiplyScalar(0.18)).add(spot.setFromMatrixPosition(b[i + 1].matrixWorld).multiplyScalar(0.32));
    at.sub(spot.set(chair.x, chair.floor, chair.z));
    const [s, c] = [sin(chair.yaw), cos(chair.yaw)];
    this.lap.set(at.x * c - at.z * s, at.y + 0.083 * profile.scale, at.x * s + at.z * c);
  }

  private arm(
    hand: Hand,
    { time }: Scene,
    { jump, dt, talk, said, heat, scribble, shot }: { jump: boolean; dt: number; talk: number; said: number; heat: number; scribble: number; shot: number },
  ) {
    const { job, lap, now, table } = this,
      { bones: b } = this.body,
      e = hand.side,
      main = (e === 1) === (this.main === 1),
      ph = this.own * 6.283 + e;
    const typing = now.work > 0.35 ? 1 : 0;
    // At rest: one hand on the other in the lap, or each on its own thigh.
    const folded = job === "listen" && (this.own * 5.1) % 1 < 0.5;
    let to = folded
      ? hold([e * 0.068, lap.y + 0.05 + (main ? 0.024 : 0), lap.z - 0.075], [-e * 0.8, -0.12, 0.6], [-e * 0.3, -0.95, 0.05], 0.24)
      : hold([e * 0.118, lap.y + 0.042, lap.z - 0.045 + 0.03 * sin(ph * 4)], [-e * (0.28 + 0.12 * sin(ph * 2)), -0.16, 1], [-e * 0.12, -1, -0.1], 0.2);
    const i = e === 1 ? 12 : 6,
      [arm, elbow, wrist] = [b[i], b[i + 1], b[i + 2]],
      collar = b[e === 1 ? 19 : 18];
    let quick = 6.5,
      asks = 0;
    const beat = (rate: number, k = 0) => sin(time * rate + ph * 3 + k);
    if (job === "laptop") {
      const hit = typing * max(0, beat(17, e * 1.3)) * max(0, 0.4 + beat(1.9));
      to = hold([e * (0.088 + 0.006 * typing * beat(3.1)), lap.y + 0.058 - 0.006 * hit, lap.z - 0.085 - 0.012 * (1 - typing)], [-e * 0.16, -0.14 - 0.08 * hit, 1], [0, -1, -0.1], 0.3 + 0.16 * hit);
    } else if (job === "notes") {
      if (main) {
        const row = (time * 0.11 + this.own) % 1,
          run = (time * (0.55 + 0.5 * scribble) + this.own) % 1;
        to = typing
          ? hold([e * 0.045 + 0.1 * (run - 0.5) * 0.9, lap.y + 0.052 + 0.003 * beat(21), lap.z - 0.06 - 0.07 * row + 0.004 * beat(26)], [-e * 0.3, -0.25, 1], [-e * 0.62, -0.78, 0], 0.52)
          : hold([e * 0.1, lap.y + 0.06, lap.z - 0.09], [-e * 0.3, -0.2, 1], [-e * 0.7, -0.7, 0], 0.5);
      } else to = hold([e * 0.125, lap.y + 0.05, lap.z - 0.05], [-e * 0.62, -0.2, 0.85], [-e * 0.2, -1, 0.1], 0.34);
    } else if (job === "phone" && main) {
      to = hold([e * 0.15, lap.y + 0.24 + 0.006 * beat(0.9), lap.z + 0.05], [-e * 0.1, 0.24, 1], [-e * 0.92, 0.3, 0], 0.62);
    } else if (job === "camera") {
      // Both hands at the camera, which hangs on the head.
      const skull = b[2];
      const at = main ? spot.set(e * 0.118, -0.075, 0.115) : spot.set(e * 0.062, -0.135, 0.17);
      at.applyMatrix4(skull.matrixWorld);
      this.local(at);
      to = main ? hold([at.x, at.y, at.z], [-e * 0.28, 0.62, 0.72], [-e * 0.95, 0.05, 0.3], 0.5 + 0.12 * shot) : hold([at.x, at.y, at.z], [-e * 0.35, 0.3, 0.9], [-e * 0.2, 0.95, -0.25], 0.46);
      quick = 14;
    } else if (job === "table") {
      // Folded on the table. While he talks they open, and one of them makes the point.
      to = hold([e * 0.088, table + 0.05 + (main ? 0.012 : 0), 0.4], [-e * 0.78, -0.02, 0.62], [-e * 0.45, -0.85, 0.1], 0.42);
      if (talk > 0.02) {
        const lively = main ? 1 : 0.55,
          lift = (0.05 + 0.075 * (0.5 + 0.5 * beat(1.7)) + 0.04 * max(0, beat(4.3))) * lively;
        const open = hold(
          [e * (0.16 + 0.05 * beat(1.1)), table + 0.06 + lift, 0.4 + 0.035 * beat(1.9, 1)],
          [-e * 0.22, 0.28 + 0.2 * beat(2.1), 1],
          [-e * 0.8, 0.3 + 0.35 * beat(0.9), 0.1],
          0.2 + 0.12 * beat(1.3),
        );
        to = blend(to, open, talk);
      }
    } else if (job === "papers") {
      to = hold([e * 0.17, table + 0.035, 0.36 + 0.02 * beat(0.4)], [-e * 0.45, -0.05, 0.9], [-e * 0.05, -1, 0], 0.18);
      if (main && now.work > 0.5) to = hold([e * (0.1 + 0.02 * beat(0.7)), table + 0.045, 0.37], [-e * 0.3, -0.12, 1], [-e * 0.6, -0.8, 0], 0.5);
    }
    else if (job === "meal") {
      to = this.feeds(main, e, talk, beat);
      quick = 9;
    } else if (job === "listen" && main && talk > 0.02 && this.mic <= 0.02) {
      // One hand makes the point, above the lap.
      to = blend(
        to,
        hold([e * (0.17 + 0.04 * beat(1.1)), lap.y + 0.15 + 0.07 * beat(1.7), lap.z + 0.02], [-e * 0.2, 0.25 + 0.2 * beat(2.1), 1], [-e * 0.7, 0.6, 0.1], 0.2 + 0.1 * beat(1.3)),
        talk,
      );
    }
    // The phone goes on recording in the other one.
    if (main === (job !== "phone") && now.raise > 0.01 && job !== "table" && job !== "papers") {
      // From photos of 78 people with one hand up: the elbow is above the shoulder. Two out of three hold the arm
      // some 120 degrees from hanging, the rest reach up, and the forearm leans to the head.
      const reaches = (this.own * 3.7) % 1,
        high = reaches > 0.66 ? 2.42 + 0.3 * (reaches - 0.66) : 1.98 + 0.25 * reaches,
        front = 0.3 + 0.2 * ((this.own * 7.9) % 1),
        wave = 0.05 * (0.4 + heat) * beat(5.3),
        lean = lerp(0.5, 0.05, (this.own * 5.3) % 1) + wave;
      // The arm goes with the chest, and the shoulder up with the arm. The forearm is upright in the room.
      aim.set(e * sin(high) * cos(front), -cos(high), sin(high) * sin(front));
      arm.quaternion.setFromUnitVectors(down, aim);
      shrug(collar, arm, e);
      collar.updateMatrixWorld(true);
      const fore = spot.setFromMatrixPosition(wrist.matrixWorld).distanceTo(at.setFromMatrixPosition(elbow.matrixWorld));
      this.local(at).add(spot.set(-e * sin(lean), cos(lean), 0.14).setLength(fore));
      const raised = hold([at.x, at.y, at.z], [-e * (0.1 + 0.5 * wave), 1, -0.06], [-e * 0.25, 0.05, 1], job === "notes" ? 0.5 : 0.1);
      arm.quaternion.identity();
      collar.quaternion.identity();
      collar.updateMatrixWorld(true);
      asks = now.raise;
      if (now.raise > 0.5) to = raised;
      quick = 5.6;
    }
    if (this.mic > 0.02) {
      if (main) {
        // The microphone just below the lips
        const mouth = spot.set(0, -0.032, 0.148).applyMatrix4(b[2].matrixWorld);
        this.local(mouth);
        if (this.mic > 0.3) to = hold([mouth.x + e * 0.048, mouth.y - 0.16, mouth.z - 0.016], [-e * 0.55, 0.42, 0.72], [-e * 0.85, 0.1, -0.5], 0.78);
        quick = 7;
      } else if (talk > 0.1)
        to = blend(
          to,
          hold([e * (0.2 + 0.03 * beat(1.2)), lap.y + 0.17 + 0.06 * beat(1.9), lap.z - 0.02], [-e * 0.2, 0.25 + 0.25 * sin(said * 2.4), 1], [-e * 0.65, 0.7, 0.1], 0.16),
          talk,
        );
    }
    hand.go(to, jump ? 0 : dt, quick);
    this.settle(hand, asks);
  }

  /** The arm follows its hand. `asks` is how far it is up for a question. */
  private settle(hand: Hand, asks = 0) {
    const { job } = this,
      { bones: b } = this.body,
      e = hand.side,
      i = e === 1 ? 12 : 6,
      [arm, elbow, wrist] = [b[i], b[i + 1], b[i + 2]],
      collar = b[e === 1 ? 19 : 18];
    const point = this.place(new T.Vector3().copy(hand.at));
    // Elbows hang, and go out a little when the hand is up.
    const lifted = smoothstep(hand.at.y, this.lap.y + 0.35, this.lap.y + 0.8);
    pole.set(e * (job === "camera" ? 0.3 : lerp(0.42, 0.75, lifted)), -1, job === "camera" ? 0.15 : lerp(-0.5, 0, lifted));
    if (asks > 0) pole.lerp(aim, lifted * asks);
    at.copy(pole);
    reach(arm, elbow, wrist, point, pole);
    shrug(collar, arm, e);
    collar.updateMatrixWorld(true);
    // A hand that is up leaves the elbow little choice, so its way has to be right.
    if (asks > 0) pole.lerp(at.applyQuaternion(handQ.copy(collar.quaternion).invert()), lifted * asks);
    reach(arm, elbow, wrist, point, pole);
    arm.updateMatrixWorld(true);
    // The hand keeps its turn in the room. Most of a roll goes to the forearm, as it does in a real arm.
    handQ.setFromAxisAngle(up, this.chair.yaw).multiply(hand.turn);
    elbow.getWorldQuaternion(foreQ).invert().multiply(handQ);
    let roll = 2 * atan2(foreQ.y, foreQ.w);
    if (roll > PI) roll -= 2 * PI;
    if (roll < -PI) roll += 2 * PI;
    roll = clamp(roll * 0.62, -1.5, 1.5);
    elbow.quaternion.multiply(twistQ.setFromAxisAngle(up, roll));
    foreQ.premultiply(twistQ.invert());
    const angle = 2 * Math.acos(min(1, Math.abs(foreQ.w)));
    if (angle > 1.15) foreQ.slerp(none, 1 - 1.15 / angle);
    wrist.quaternion.copy(foreQ);
    arm.updateMatrixWorld(true);
  }

  /** One mouthful after another, a drink now and then, and a pause. Nobody puts a fork into the mouth while talking. */
  private eats(time: number, busy: boolean) {
    const at = time / MOUTHFUL + this.own * 9.7,
      u = at % 1,
      luck = Math.abs((sin(Math.floor(at) * 7.13 + this.own * 311) * 43758.5) % 1),
      up = smoothstep(u, 0.34, 0.46) * (1 - smoothstep(u, 0.55, 0.68));
    const drinks = luck < 0.16,
      eats = luck > 0.34;
    this.bite = busy || !eats ? 0 : up;
    this.sip = busy || !drinks ? 0 : up;
    this.drinks = !busy && drinks && u > 0.2 && u < 0.84;
  }
  /** Down to the plate while the fork is busy there, and up to the others between two mouthfuls. */
  private looksDown(luck: number, talk: number) {
    return (this.alone ? 0.95 : luck < 0.5 ? 0.85 : 0.1) * (1 - 0.85 * max(this.bite, this.sip)) * (1 - talk);
  }
  private feeds(main: boolean, e: number, talk: number, beat: (rate: number, k?: number) => number): Hold {
    const { table, bite, sip } = this,
      y = table + PLATE.y;
    const mouth = spot.set(0, -0.036, 0.142).applyMatrix4(this.body.bones[2].matrixWorld);
    this.local(mouth);
    /** The end of the fork goes to `p`. */
    const fork = (p: [number, number, number], fingers: [number, number, number], palm: [number, number, number]) => {
      const to = hold(p, fingers, palm, 0.62);
      to.at.sub(tip.copy(FORK.at).setX(e * FORK.at.x).applyQuaternion(turnOf(to, e, twistQ)));
      return to;
    };
    if (main) {
      const stab = 0.014 * max(0, beat(3.1)) * (1 - talk);
      const low = fork([0.035 * beat(0.9), y + 0.012 + stab, PLATE.z + 0.03 * beat(1.3, 1)], [-e * 0.35, -0.45, 0.75], [-e * 0.6, -0.7, -0.35]);
      // While somebody talks, the fork makes the point.
      if (talk > 0.02) return blend(low, hold([e * (0.17 + 0.03 * beat(1.1)), table + 0.13 + 0.05 * beat(1.7), 0.4 + 0.03 * beat(1.9, 1)], [-e * 0.45, 0.1 + 0.15 * beat(2.1), 1], [-e * 0.85, -0.3, 0.1], 0.62), talk);
      return bite ? blend(low, fork([mouth.x, mouth.y + 0.015, mouth.z - 0.023], [-e * 0.9, 0.3, -0.1], [-e * 0.1, -0.2, -0.95]), bite) : low;
    }
    const rest = hold([e * 0.2, table + 0.05, 0.325], [-e * 0.96, -0.1, 0.24], [0, -1, 0.1], 0.32);
    if (talk > 0.02) return blend(rest, hold([e * (0.19 + 0.04 * beat(1.2)), table + 0.14 + 0.06 * beat(1.9), 0.42], [-e * 0.25, 0.3 + 0.2 * beat(2.3), 1], [-e * 0.7, 0.55, 0.1], 0.18), 0.8 * talk);
    if (!this.drinks) return rest;
    // Around the glass with the thumb up, and then its rim to the lips
    const grasp = hold([e * (GLASS.x + 0.052), table + GLASS.y, GLASS.z - 0.082], [-e * 0.22, 0, 1], [-e, 0, -0.15], 0.55);
    return sip ? blend(grasp, hold([mouth.x + e * 0.085, mouth.y - 0.062, mouth.z + 0.085], [-e * 0.84, 0.42, 0.1], [-e * 0.3, -0.45, -0.84], 0.55), sip) : grasp;
  }

  /** On the feet: along a way with a tray, or behind the counter. `hands` gives the place of each in the space of the body. */
  stand(dt: number, time: number, way: Stride, hands: (side: number) => Hold) {
    const { body, chair } = this,
      { bones: b, profile, surface, mesh } = body,
      ph = this.own * 6.283,
      bent = way.bent ?? 0;
    Object.assign(chair, { x: way.x, z: way.z, yaw: way.yaw });
    followPath(mesh, profile, way.x, way.z, way.yaw, way.distance, way.speed, false);
    b[1].rotation.x += 0.42 * bent;
    b[2].rotation.x += 0.12 + 0.3 * bent;
    b[0].updateMatrixWorld(true);
    for (const hand of this.hands) {
      hand.go(hands(hand.side), this.fresh ? 0 : dt, 10);
      this.settle(hand);
    }
    surface.grip.set(this.hands[0].grip, this.hands[1].grip);
    surface.animate(time, ph, 0, 0, 0, 0, 0, 0, 0.2 + 0.3 * max(0, this.warmth));
    surface.attend(time, ph, 0, -0.1);
    this.head.set(0, 0.045, 0.05).applyMatrix4(b[2].matrixWorld);
    this.fresh = false;
  }

  /** From the room to the space of the chair. */
  private local(p: T.Vector3) {
    const { x, z, yaw, floor } = this.chair,
      [s, c] = [sin(yaw), cos(yaw)],
      [dx, dz] = [p.x - x, p.z - z];
    return p.set(dx * c - dz * s, p.y - floor, dx * s + dz * c);
  }
}

function blend(a: Hold, b: Hold, share: number): Hold {
  a.at.lerp(b.at, share);
  a.fingers.lerp(b.fingers, share);
  a.palm.lerp(b.palm, share);
  a.grip = lerp(a.grip, b.grip, share);
  return a;
}
