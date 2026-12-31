/// <reference types="vite/client" />
import * as T from "three";
import index from "./maps/motion/motion.json";

// Recorded and hand-keyed movement for the match bodies. tools/motion fits
// the recordings to the rig and packs them (see its README for the source).
// Each frame holds the turn of every joint against its parent, the pelvis,
// and how firmly each boot stands on the grass.

/** The rig bones a frame holds, in this order. */
export const JOINTS = [0, 1, 16, 17, 2, 18, 19, 6, 7, 8, 12, 13, 14, 3, 4, 5, 9, 10, 11, 20, 21] as const;
/** Where each joint's mirror image sits in that order. */
const OPPOSITE = JOINTS.map((bone) => {
  const swap: Record<number, number> = { 18: 19, 19: 18, 6: 12, 7: 13, 8: 14, 12: 6, 13: 7, 14: 8, 3: 9, 4: 10, 5: 11, 9: 3, 10: 4, 11: 5, 20: 21, 21: 20 };
  return JOINTS.indexOf((swap[bone] ?? bone) as (typeof JOINTS)[number]);
});
/** Joints by part of the body, as places in JOINTS. */
export const TRUNK = [1, 2, 3, 4];
export const ARM = { right: [5, 7, 8, 9], left: [6, 10, 11, 12] };
export const LEG = { right: [13, 14, 15, 19], left: [16, 17, 18, 20] };

const TURNS = JOINTS.length * 4;
const FRAME = TURNS + 3 + 2;
const TURN = 1 / 32767,
  METRE = 1 / 4000,
  WEIGHT = 1 / 1000;

export interface Clip {
  frames: number;
  fps: number;
  loop: boolean;
  /** Metres covered in one cycle, for walking and running. */
  length: number;
  /** Named moments of an action, in seconds. */
  marks: Record<string, number>;
  data: Int16Array;
}
export type Motion = Record<string, Clip>;

export function parseMotion(bin: ArrayBuffer): Motion {
  const all = new Int16Array(bin);
  return Object.fromEntries(
    Object.entries(index as Record<string, { at: number; frames: number; fps: number; loop: boolean; length: number; marks?: Record<string, number> }>).map(
      ([name, c]) => [name, { ...c, marks: c.marks ?? {}, data: all.subarray(c.at, c.at + c.frames * FRAME) }],
    ),
  );
}

export async function loadMotion(signal: AbortSignal) {
  const response = await fetch(new URL("./maps/motion/motion.bin", import.meta.url), { signal });
  if (!response.ok) throw new Error("Missing motion.bin");
  return parseMotion(await response.arrayBuffer());
}

/** One moment of the whole body: joint turns, the pelvis in metres, and how firmly the left and right boots stand. */
export class Pose {
  turns = new Float32Array(TURNS);
  hips = new Float32Array(3);
  feet = new Float32Array(2);

  copy(o: Pose) {
    this.turns.set(o.turns);
    this.hips.set(o.hips);
    this.feet.set(o.feet);
    return this;
  }

  /** Read a clip. `at` is a phase from 0 to 1 for a cycle, or seconds for an action. */
  read(clip: Clip, at: number) {
    const { frames, data, loop } = clip;
    const x = loop ? (at - Math.floor(at)) * frames : Math.min(frames - 1, Math.max(0, at * clip.fps));
    const i = Math.min(frames - 1, Math.floor(x)),
      u = x - i;
    const wrap = (k: number) => (loop ? (k + frames) % frames : Math.min(frames - 1, Math.max(0, k))) * FRAME;
    // Catmull-Rom through four frames keeps fast swings round at any frame rate.
    const a = wrap(i - 1),
      b = wrap(i),
      c = wrap(i + 1),
      d = wrap(i + 2);
    const u2 = u * u,
      u3 = u2 * u;
    const wa = -0.5 * u3 + u2 - 0.5 * u,
      wb = 1.5 * u3 - 2.5 * u2 + 1,
      wc = -1.5 * u3 + 2 * u2 + 0.5 * u,
      wd = 0.5 * u3 - 0.5 * u2;
    const { turns, hips, feet } = this;
    for (let j = 0; j < TURNS; j += 4) {
      // A cycle's last frame can hold the same turn with every sign flipped.
      const dot = (e: number) =>
        data[b + j] * data[e + j] + data[b + j + 1] * data[e + j + 1] + data[b + j + 2] * data[e + j + 2] + data[b + j + 3] * data[e + j + 3];
      const sa = dot(a) < 0 ? -wa : wa,
        sc = dot(c) < 0 ? -wc : wc,
        sd = dot(d) < 0 ? -wd : wd;
      let n = 0;
      for (let k = 0; k < 4; k++) {
        const v = (data[a + j + k] * sa + data[b + j + k] * wb + data[c + j + k] * sc + data[d + j + k] * sd) * TURN;
        turns[j + k] = v;
        n += v * v;
      }
      n = 1 / Math.sqrt(n || 1);
      for (let k = 0; k < 4; k++) turns[j + k] *= n;
    }
    for (let k = 0; k < 3; k++) {
      const o = TURNS + k;
      hips[k] = (data[a + o] * wa + data[b + o] * wb + data[c + o] * wc + data[d + o] * wd) * METRE;
    }
    for (let k = 0; k < 2; k++) {
      const o = TURNS + 3 + k;
      feet[k] = (data[b + o] + (data[c + o] - data[b + o]) * u) * WEIGHT;
    }
    return this;
  }

  /** The spine, head and arms may lead or follow the weight transfer below. */
  mix(o: Pose, w: number, upper = w) {
    if (w <= 0 && upper <= 0) return this;
    if (w >= 1 && upper >= 1) return this.copy(o);
    for (let j = 0; j < TURNS; j += 4) {
      const torso = j > 0 && j < LEG.right[0] * 4;
      turnTo(this.turns, j, o.turns, j, torso ? upper : w);
    }
    for (let k = 0; k < 3; k++) this.hips[k] += (o.hips[k] - this.hips[k]) * w;
    for (let k = 0; k < 2; k++) this.feet[k] += (o.feet[k] - this.feet[k]) * w;
    return this;
  }

  /** The same moment seen in a mirror: left becomes right. */
  mirror() {
    const { turns: t, hips, feet } = this;
    for (let s = 0; s < JOINTS.length; s++) {
      const o = OPPOSITE[s];
      if (o < s) continue;
      for (let k = 0; k < 4; k++) {
        const sign = k === 1 || k === 2 ? -1 : 1;
        const a = t[s * 4 + k];
        t[s * 4 + k] = sign * t[o * 4 + k];
        t[o * 4 + k] = sign * a;
      }
    }
    hips[0] = -hips[0];
    [feet[0], feet[1]] = [feet[1], feet[0]];
    return this;
  }

  /** Turn one joint further about an axis of its own. */
  bend(joint: number, x: number, y = 0, z = 0) {
    qa.fromArray(this.turns, joint * 4).multiply(qb.setFromEuler(euler.set(x, y, z, "YXZ")));
    qa.toArray(this.turns, joint * 4);
    return this;
  }
}

const qa = new T.Quaternion(),
  qb = new T.Quaternion(),
  euler = new T.Euler();

/** Blend four numbers of a towards b along the shorter arc. */
function turnTo(a: Float32Array, i: number, b: Float32Array, j: number, w: number) {
  const same = a[i] * b[j] + a[i + 1] * b[j + 1] + a[i + 2] * b[j + 2] + a[i + 3] * b[j + 3] >= 0 ? w : -w;
  let n = 0;
  for (let k = 0; k < 4; k++) {
    a[i + k] = a[i + k] * (1 - w) + b[j + k] * same;
    n += a[i + k] * a[i + k];
  }
  n = 1 / Math.sqrt(n || 1);
  for (let k = 0; k < 4; k++) a[i + k] *= n;
}

/** Lay some joints of a pose on the rig. */
export function wear(pose: Pose, bones: T.Bone[], joints: readonly number[], weight = 1) {
  if (weight <= 0) return;
  for (const j of joints) {
    const bone = bones[JOINTS[j]];
    if (weight >= 1) bone.quaternion.fromArray(pose.turns, j * 4);
    else bone.quaternion.slerp(qa.fromArray(pose.turns, j * 4), weight);
  }
}

const THIGH = 0.435,
  SHIN = 0.435,
  HIP = [0.1114, -0.018] as const;
/** The joint of the toes, from the ankle: up and ahead. */
export const TOE = [-0.0726, 0.1311] as const;
const joint = new T.Vector3(),
  limb = new T.Quaternion();
export interface Foot {
  /** The ankle and the ball of the foot, measured from the grass under the pose's own origin. */
  ankle: T.Vector3;
  toe: T.Vector3;
  /** Which way the whole foot points, in the same frame. */
  turn: T.Quaternion;
}
export const newFoot = (): Foot => ({ ankle: new T.Vector3(), toe: new T.Vector3(), turn: new T.Quaternion() });

/** Where an action has carried the hips by a moment, along the ground. */
export function hipsAt(clip: Clip, seconds: number, out: T.Vector3) {
  const x = Math.min(clip.frames - 1, Math.max(0, seconds * clip.fps));
  const i = Math.floor(x),
    a = i * FRAME + TURNS,
    b = Math.min(clip.frames - 1, i + 1) * FRAME + TURNS;
  const at = (k: number) => (clip.data[a + k] + (clip.data[b + k] - clip.data[a + k]) * (x - i)) * METRE;
  return out.set(at(0), 0, at(2));
}

/** How deep the studs press into the turf. */
export const PRESS = 0.012;
/** The ankle's height above the grass in a flat boot. */
export const SOLE = 0.079 - PRESS;
/** How high the hips ride on legs `leg` times the model's. */
export const hipHeight = (height: number, leg: number) => (height - SOLE) * leg + SOLE;

// The model's own spine, from the pelvis to the middle of the head.
const SPINE = [
  [0, 0.03, 0],
  [0, 0.165, 0],
  [0, 0.3502, 0.0133],
  [0, 0.0986, 0.0351],
  [0, 0.062, 0.018],
] as const;

/** Open the chest to meet a cross. The running take started as a hurdle
 * jump, so let the push-off leg trail rather than tucking both knees up.
 * Use the same shape when measuring the reach and dressing the player. */
export function extendHeader(pose: Pose, running: boolean, weight: number) {
  pose.bend(TRUNK[0], -(running ? 0.28 : 0.15) * weight);
  pose.bend(TRUNK[2], -0.09 * weight);
  if (running) {
    pose.bend(LEG.left[0], 0.72 * weight);
    pose.bend(LEG.left[1], -0.29 * weight);
    pose.bend(LEG.right[0], 0.19 * weight);
  }
}

/** The middle of the head, measured like a foot. */
export function headOf(pose: Pose, leg: number, out: T.Vector3) {
  out.set(pose.hips[0], hipHeight(pose.hips[1], leg), pose.hips[2]);
  limb.fromArray(pose.turns, 0);
  SPINE.forEach(([x, y, z], k) => {
    out.add(joint.set(x, y, z).applyQuaternion(limb));
    if (k < TRUNK.length) limb.multiply(qa.fromArray(pose.turns, TRUNK[k] * 4));
  });
  return out;
}

/** Where a pose puts a boot, for a player with legs `leg` times the model's. */
export function footOf(pose: Pose, side: number, leg: number, out: Foot) {
  const [h, s, a] = side === 1 ? LEG.left : LEG.right;
  limb.fromArray(pose.turns, 0);
  out.ankle.set(pose.hips[0], hipHeight(pose.hips[1], leg), pose.hips[2]).add(joint.set(side * HIP[0], HIP[1], 0).applyQuaternion(limb));
  limb.multiply(qa.fromArray(pose.turns, h * 4));
  out.ankle.add(joint.set(0, -THIGH * leg, 0).applyQuaternion(limb));
  limb.multiply(qa.fromArray(pose.turns, s * 4));
  out.ankle.add(joint.set(0, -SHIN * leg, 0).applyQuaternion(limb));
  out.turn.copy(limb.multiply(qa.fromArray(pose.turns, a * 4)));
  out.toe.set(0, TOE[0], TOE[1]).applyQuaternion(out.turn).add(out.ankle);
  return out;
}

const hipAt = new T.Vector3(),
  aim = new T.Vector3(),
  now = new T.Vector3(),
  parent = new T.Quaternion(),
  shinTurn = new T.Quaternion(),
  swing = new T.Quaternion();
/** Bend a leg that already holds a pose so its ankle meets a point in the
 * world. The knee keeps the plane the pose gave it, and the boot keeps the
 * direction asked for. Returns how far short a straight leg falls. */
export function plantLeg(root: T.Bone, hip: T.Bone, shin: T.Bone, ankle: T.Bone, target: T.Vector3, boot: T.Quaternion) {
  const scale = root.scale.y * hip.scale.y;
  const a = THIGH * scale,
    b = SHIN * scale;
  // Positions by hand: the matrices of a moving rig are a frame behind.
  hipAt.copy(hip.position).multiplyScalar(root.scale.y).applyQuaternion(root.quaternion).add(root.position);
  aim.subVectors(target, hipAt);
  const far = aim.length();
  const most = (a + b) * 0.9985,
    soft = (a + b) * 0.03;
  // Ease into a straight knee instead of locking it from one frame to the next.
  const start = most - soft;
  const reach = Math.max(Math.abs(a - b) + 0.05, far > start ? most - soft * Math.exp((start - far) / soft) : far);
  const bend = Math.PI - Math.acos(T.MathUtils.clamp((a * a + b * b - reach * reach) / (2 * a * b), -1, 1));
  // Keep only the hinge of the knee; its small sideways turns stay with the pose.
  const q = shin.quaternion;
  const old = 2 * Math.atan2(q.x, q.w);
  q.multiply(qa.setFromAxisAngle(X, wrapAngle(bend - old)));
  now.set(0, -b, 0).applyQuaternion(q).add(joint.set(0, -a, 0));
  parent.copy(root.quaternion);
  now.applyQuaternion(hip.quaternion).applyQuaternion(parent).normalize();
  swing.setFromUnitVectors(now, aim.normalize());
  // World turn of the thigh, brought back under the pelvis.
  limb.copy(parent).multiply(hip.quaternion).premultiply(swing);
  hip.quaternion.copy(parent).invert().multiply(limb);
  shinTurn.copy(limb).multiply(shin.quaternion);
  ankle.quaternion.copy(shinTurn).invert().multiply(boot);
  return far - reach;
}
const X = new T.Vector3(1, 0, 0);
const wrapAngle = (a: number) => Math.atan2(Math.sin(a), Math.cos(a));
