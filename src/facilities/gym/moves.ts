import * as T from "three";
import { gestureArm, gestureContact, palmReach, placeLeg, shrug } from "../../screens/career/live/three/ik";
import { act, hold } from "../../screens/career/live/three/celebrations";
import type { Identity } from "../../screens/career/live/three/identity";
import { stretch } from "../estate/stretches";
import type { Station } from "./plan";

// What the body does at each machine. Every picture begins from a plain
// stance, puts the pelvis and the back where the exercise wants them, and then
// solves the legs to the floor or the pedals and the hands to the bar.

const { sin, cos, max, PI, hypot, sqrt } = Math;
const { clamp, lerp, smoothstep } = T.MathUtils;
const UP = new T.Vector3(0, 1, 0);

/** Heights that the machines and the bodies share, in metres. */
export const gear = { bench: 0.44, seat: 0.46, table: 0.72, mat: 0.016, rail: 0.34, crank: 0.17, axle: { y: 0.34, z: 0.02 }, flywheel: 0.24 } as const;

export interface Body {
  bones: T.Bone[];
  profile: Identity;
  grip: T.Vector2;
}
/** Where the things in his hands and under his feet are in this picture. */
export interface Held {
  /** The bar between both hands, along his left and right. */
  bar: T.Matrix4;
  /** One for each hand, along the way that the thumb points. */
  hands: [right: T.Matrix4, left: T.Matrix4];
  /** Turn of the cranks. */
  turn: number;
  /** How far the seat of the rower has rolled back. */
  slide: number;
}
/** What his face and his chest show. */
export interface Strain {
  effort: number;
  /** A hard part of the lift. */
  push: number;
}
export const held = (): Held => ({ bar: new T.Matrix4(), hands: [new T.Matrix4(), new T.Matrix4()], turn: 0, slide: 0 });

const point = new T.Vector3(),
  other = new T.Vector3(),
  thumb = new T.Vector3(),
  across = new T.Vector3(),
  ahead = new T.Vector3(),
  q = new T.Quaternion(),
  q2 = new T.Quaternion(),
  e = new T.Euler();
const sides = [-1, 1] as const;
const legOf = (side: number) => (side > 0 ? 9 : 3);
const armOf = (side: number) => (side > 0 ? 12 : 6);

/** Height of the pelvis of somebody who stands. */
const standing = (p: Identity) => (p.hips - 0.05) * p.scale;

/** How far a lift has gone, from 0 to 1 and back, `n` times and then a rest. `hard` is the way against the weight. */
function reps(time: number, one: number, n: number, rest: number) {
  const t = ((time % (one * n + rest)) + one * n + rest) % (one * n + rest);
  if (t >= one * n) return { at: 0, hard: 0, rest: smoothstep(t - one * n, 0, 0.8) * (1 - smoothstep(t, one * n + rest - 0.8, one * n + rest)) };
  const k = (t % one) / one,
    at = k < 0.52 ? smoothstep(k, 0.02, 0.5) : 1 - smoothstep(k, 0.55, 0.96);
  return { at, hard: k > 0.52 && k < 0.96 ? sin(((k - 0.52) / 0.44) * PI) : 0, rest: 0 };
}

/** From the space of a station to the room: to his left, up, and ahead of him. */
function spot(out: T.Vector3, { x, z, yaw }: Station, left: number, y: number, front: number) {
  return out.set(x + cos(yaw) * left + sin(yaw) * front, y, z - sin(yaw) * left + cos(yaw) * front);
}

/** A plain stance, with every joint in a known place. */
function plain({ bones: b, profile, grip }: Body, s: Station, y = standing(profile)) {
  b[0].position.set(s.x, y, s.z);
  b[0].rotation.set(0, s.yaw, 0, "YXZ");
  for (const i of [1, 2, 16, 17, 18, 19]) b[i].rotation.set(0, 0, 0);
  for (const side of sides) {
    const [l, a] = [legOf(side), armOf(side)];
    b[l].rotation.set(0, 0, 0.03 * side, "ZXY");
    b[l + 1].rotation.set(0.02, 0, 0);
    b[l + 2].rotation.set(0, 0, 0);
    b[side > 0 ? 21 : 20].rotation.set(0, 0, 0);
    b[a].rotation.set(0.05, 0.17 * side, 0.13 * side, "ZXY");
    b[a + 1].rotation.set(-0.24, 0, 0);
    b[a + 2].rotation.set(0, 0, 0);
  }
  grip.set(0.18, 0.18);
}

/** The ankle at `at` in the room. The sole keeps its angle there, whatever the pelvis does. `pitch` lifts the heel. */
function foot(b: T.Bone[], side: number, at: T.Vector3, yaw: number, pitch = 0) {
  const i = legOf(side);
  b[0].worldToLocal(other.copy(at));
  placeLeg(b[i], b[i + 1], b[i + 2], other, 0, 0);
  b[i].updateMatrixWorld(true);
  b[i + 1].getWorldQuaternion(q).invert();
  b[i + 2].quaternion.copy(q.multiply(q2.setFromEuler(e.set(pitch, yaw, 0, "YXZ"))));
  b[i + 2].updateMatrixWorld(true);
}
/** Height of the ankle over a flat sole without studs. */
const SOLE = 0.069;
const sole = (p: Identity) => SOLE * p.scale;
/** Both feet flat on the floor, `wide` from the middle, `front` ahead of it, and turned out a little. */
function planted({ bones: b, profile }: Body, s: Station, wide: number, front: number, out = 0.2, y = 0) {
  for (const side of sides) foot(b, side, spot(point, s, side * wide * profile.scale, y + sole(profile), front), s.yaw + side * out);
}

/** The middle of a palm at `at`. `thumbs` is the way that the thumb points, so that the fist lies along a bar. */
function hand(b: T.Bone[], side: number, at: T.Vector3, thumbs?: T.Vector3, high = 0) {
  const a = armOf(side),
    collar = b[side > 0 ? 19 : 18];
  palmReach(b[a], b[a + 1], b[a + 2], at, side, 1, high);
  shrug(collar, b[a], side);
  collar.updateMatrixWorld(true);
  palmReach(b[a], b[a + 1], b[a + 2], at, side, 1, high);
  b[a].updateMatrixWorld(true);
  if (!thumbs) return;
  // The forearm does most of the turn. All of it at the wrist would pinch the skin.
  b[a + 1].getWorldQuaternion(q).invert();
  const v = other.copy(thumbs).applyQuaternion(q),
    turn = clamp(Math.atan2(v.x, v.z), -2.2, 2.2);
  b[a + 1].rotateY(turn * 0.6);
  b[a + 2].rotation.set(0, turn * 0.4, 0);
  b[a].updateMatrixWorld(true);
}
/** Both hands on a bar. `over` has the thumbs towards each other. */
function grab({ bones: b, grip }: Body, bar: T.Matrix4, wide: number, over = true, high = 0) {
  across.setFromMatrixColumn(bar, 0);
  for (const side of sides) {
    point.setFromMatrixPosition(bar).addScaledVector(across, side * wide);
    hand(b, side, point, thumb.copy(across).multiplyScalar(over ? -side : side), high);
  }
  grip.set(0.85, 0.85);
}
const barAt = (bar: T.Matrix4, { yaw }: Station, at: T.Vector3) => bar.makeRotationY(yaw).setPosition(at);

/** The thing in a fist lies along the thumb. */
function fist(b: T.Bone[], side: number, out: T.Matrix4) {
  const wrist = b[armOf(side) + 2];
  point.set(0, -0.085, 0.004).applyMatrix4(wrist.matrixWorld);
  return out.makeRotationFromQuaternion(wrist.getWorldQuaternion(q)).setPosition(point);
}

/** The head turns to a place, as far as the neck lets it. */
export function gaze(b: T.Bone[], at: T.Vector3, weight: number) {
  if (weight <= 0) return;
  b[17].worldToLocal(point.copy(at)).sub(b[2].position);
  const yaw = clamp(Math.atan2(point.x, point.z), -1.15, 1.15),
    pitch = clamp(-Math.atan2(point.y, hypot(point.x, point.z)), -0.6, 0.5);
  // Nobody looks over his own back.
  const w = weight * (1 - smoothstep(Math.abs(Math.atan2(point.x, point.z)), 1.5, 2.3));
  b[2].quaternion.slerp(q.setFromEuler(e.set(pitch, yaw, 0, "YXZ")), w);
  b[2].updateMatrixWorld(true);
}

interface Scene {
  s: Station;
  time: number;
  out: Held;
  /** The one he helps or treats, already in his place. */
  mate?: { body: Body; out: Held };
}
type Work = (body: Body, scene: Scene) => Strain;

const chestPoint = (b: T.Bone[], x: number, y: number, z: number) => point.set(x, y, z).applyMatrix4(b[16].matrixWorld);

/** Down with a weight and up again. `bar` is on his shoulders, or a kettlebell before his chest. */
function squat(body: Body, { s, time, out }: Scene, bell: boolean): Strain {
  const { bones: b, profile: p } = body,
    { at, hard, rest } = reps(time, bell ? 2.9 : 3.5, bell ? 9 : 6, bell ? 5 : 6),
    breath = sin(time * 2.1) * 0.012;
  plain(body, s, lerp(standing(p) - 0.012, 0.6 * p.scale, at));
  b[0].rotation.x = (bell ? 0.34 : 0.52) * at;
  b[1].rotation.x = 0.07 + 0.1 * at + breath;
  b[16].rotation.x = bell ? 0 : 0.05;
  b[2].rotation.x = -0.42 * at * (bell ? 0.7 : 1) - 0.02;
  b[0].updateMatrixWorld(true);
  // The weight stays over the middle of the feet.
  ahead.set(sin(s.yaw), 0, cos(s.yaw));
  const load = bell ? chestPoint(b, 0, 0.16, 0.06) : chestPoint(b, 0, 0.285, -0.1);
  const off = (load.x - s.x) * ahead.x + (load.z - s.z) * ahead.z;
  b[0].position.addScaledVector(ahead, 0.04 - off);
  b[0].updateMatrixWorld(true);
  planted(body, s, bell ? 0.2 : 0.19, 0, 0.3);
  if (bell) {
    barAt(out.bar, s, chestPoint(b, 0, 0.1, 0.25));
    across.setFromMatrixColumn(out.bar, 0);
    for (const side of sides) hand(b, side, point.setFromMatrixPosition(out.bar).addScaledVector(across, side * 0.062), UP);
    body.grip.set(0.6, 0.6);
  } else {
    barAt(out.bar, s, chestPoint(b, 0, 0.285, -0.1));
    grab(body, out.bar, 0.43);
  }
  return { effort: 0.5 + 0.3 * rest, push: hard };
}

const deadlift: Work = (body, { s, time, out }) => {
  const { bones: b, profile: p } = body,
    { at, hard, rest } = reps(time, 3.7, 6, 6);
  plain(body, s, lerp(standing(p) - 0.012, 0.7 * p.scale, at));
  b[0].rotation.x = 0.98 * at + 0.02;
  b[1].rotation.x = 0.05 + 0.1 * at;
  b[16].rotation.x = 0.05 * at;
  b[2].rotation.x = -0.4 * at;
  b[0].updateMatrixWorld(true);
  ahead.set(sin(s.yaw), 0, cos(s.yaw));
  const front = lerp(0.145, 0.1, at);
  // The shoulders hang over the bar, and the arms from the shoulders.
  point.setFromMatrixPosition(b[6].matrixWorld).add(other.setFromMatrixPosition(b[12].matrixWorld)).multiplyScalar(0.5);
  const off = (point.x - s.x) * ahead.x + (point.z - s.z) * ahead.z;
  b[0].position.addScaledVector(ahead, lerp(0.01, front + 0.02, at) - off);
  b[0].updateMatrixWorld(true);
  planted(body, s, 0.13, 0, 0.1);
  point.setFromMatrixPosition(b[6].matrixWorld).add(other.setFromMatrixPosition(b[12].matrixWorld)).multiplyScalar(0.5);
  const reach = 0.585 * p.scale * p.arm,
    lean = front - ((point.x - s.x) * ahead.x + (point.z - s.z) * ahead.z),
    y = max(0.235, point.y - sqrt(max(0.04, reach * reach - lean * lean - 0.006)));
  barAt(out.bar, s, spot(point, s, 0, y, front));
  grab(body, out.bar, 0.27);
  return { effort: 0.5 + 0.3 * rest, push: hard };
};

const bench: Work = (body, { s, time, out }) => {
  const { bones: b, profile: p } = body,
    { at, hard, rest } = reps(time, 3.1, 8, 7);
  plain(body, s, gear.bench + 0.105 * p.scale);
  b[0].rotation.x = -PI / 2;
  b[1].rotation.x = -0.1;
  b[16].rotation.x = 0.04;
  b[2].rotation.x = 0.12;
  b[0].updateMatrixWorld(true);
  for (const side of sides) foot(b, side, spot(point, s, side * 0.33, sole(p), 0.43 * p.scale), s.yaw + side * 0.3);
  const low = chestPoint(b, 0, 0.15, 0.17),
    [lx, ly, lz] = [low.x, low.y, low.z];
  point.setFromMatrixPosition(b[6].matrixWorld).add(other.setFromMatrixPosition(b[12].matrixWorld)).multiplyScalar(0.5);
  point.y += 0.53 * p.scale * p.arm;
  // At the bottom the bar is over the breastbone, at the top over the shoulders.
  point.lerp(other.set(lx, ly, lz), at);
  barAt(out.bar, s, point);
  grab(body, out.bar, 0.36);
  return { effort: 0.45 + 0.3 * rest, push: hard };
};

const curl: Work = (body, { s, time, out }) => {
  const { bones: b } = body,
    set = reps(time, 3.2, 7, 5);
  plain(body, s);
  b[1].rotation.x = 0.04 - 0.05 * set.hard;
  b[0].updateMatrixWorld(true);
  planted(body, s, 0.14, 0);
  // One arm after the other.
  const phase = (time / 3.2) * 2 * PI,
    on = 1 - set.rest;
  for (const side of sides) {
    const a = armOf(side),
      up = on * (0.5 - 0.5 * cos(phase + (side > 0 ? PI : 0)));
    b[a].rotation.set(0.06 - 0.24 * up, 0, 0.13 * side, "ZXY");
    b[a + 1].rotation.set(-0.14 - 2.05 * up, 0, 0);
    b[a].updateMatrixWorld(true);
    fist(b, side, out.hands[side > 0 ? 1 : 0]);
  }
  body.grip.set(0.88, 0.88);
  return { effort: 0.35, push: 0.6 * on * Math.abs(sin(phase)) };
};

const press: Work = (body, { s, time, out }) => {
  const { bones: b, profile: p } = body,
    { at, hard, rest } = reps(time + 1.6, 3, 8, 6),
    up = (1 - at) * (1 - rest);
  plain(body, s);
  b[1].rotation.x = -0.03 - 0.05 * up;
  b[0].updateMatrixWorld(true);
  planted(body, s, 0.16, 0);
  for (const side of sides) {
    const reach = 0.56 * p.scale * p.arm;
    point.setFromMatrixPosition(b[armOf(side)].matrixWorld);
    const y = point.y;
    spot(point, s, side * lerp(0.245, 0.19, up) * p.scale, y + lerp(0.045, reach, up), lerp(0.13, 0.03, up));
    hand(b, side, point, spot(thumb, { ...s, x: 0, z: 0 }, -side * 0.55, 0, 0.83), up);
    fist(b, side, out.hands[side > 0 ? 1 : 0]);
  }
  body.grip.set(0.88, 0.88);
  return { effort: 0.4 + 0.2 * rest, push: hard };
};

/** Where the saddle of the bike has to be, so that his knee stays a little bent at the bottom. */
export const saddle = (p: Identity) => gear.axle.y - gear.crank + 0.19 + sqrt((0.81 * p.leg * p.scale) ** 2 - 0.23 ** 2);
const bike: Work = (body, { s, time, out }) => {
  const { bones: b, profile: p } = body;
  const rate = 7.1 + 0.7 * sin(time * 0.13 + p.offset * 3) + 0.4 * sin(p.offset * 9),
    turn = time * 7.1 + p.offset * 5 + 0.2 * sin(time * 0.9),
    sway = sin(turn);
  plain(body, s, saddle(p) + 0.018 * p.scale);
  b[0].position.copy(spot(point, s, 0.012 * sway, b[0].position.y, -0.24));
  b[0].rotation.x = 0.42;
  b[1].rotation.set(0.3, 0.03 * sway, 0.02 * sway);
  b[16].rotation.x = 0.12;
  b[2].rotation.x = -0.6;
  b[0].updateMatrixWorld(true);
  for (const side of sides) {
    const a = turn + (side > 0 ? 0 : PI),
      toe = 0.16 + 0.2 * sin(a + 0.6),
      y = gear.axle.y + gear.crank * cos(a),
      z = gear.axle.z + gear.crank * sin(a);
    // The ball of the foot is on the pedal, and the ankle behind and above it.
    foot(b, side, spot(point, s, side * 0.115, y + 0.022 + SOLE * cos(toe) + 0.125 * sin(toe), z - 0.125 * cos(toe) + SOLE * sin(toe)), s.yaw, toe);
  }
  for (const side of sides) hand(b, side, spot(point, s, side * 0.2, 1.07 * lerp(1, p.scale, 0.5), 0.5), spot(thumb, { ...s, x: 0, z: 0 }, -side * 0.35, 0.2, 0.9));
  body.grip.set(0.75, 0.75);
  out.turn = turn;
  return { effort: 0.55 + 0.1 * (rate - 7), push: 0 };
};

const row: Work = (body, { s, time, out }) => {
  const { bones: b, profile: p } = body,
    t = ((time + p.offset) / 2.5) % 1;
  // The legs push first, then the back leans, then the arms pull. On the way forward it is the other way round.
  const part = (a: number, c: number, d: number, f: number) => smoothstep(t, a, c) * (1 - smoothstep(t, d, f));
  const legs = part(0, 0.26, 0.55, 0.98),
    back = part(0.08, 0.33, 0.44, 0.72),
    arms = part(0.2, 0.38, 0.4, 0.58);
  const far = lerp(0.47, 0.84, legs) * p.leg * p.scale,
    feet = { y: 0.27, z: 0.62 };
  out.slide = feet.z - far;
  plain(body, s, gear.rail + 0.065 + 0.092 * p.scale);
  b[0].position.copy(spot(point, s, 0, b[0].position.y, out.slide));
  b[0].rotation.x = lerp(0.42, -0.3, back);
  b[1].rotation.x = lerp(0.3, 0.1, back);
  b[16].rotation.x = lerp(0.12, 0, back);
  b[2].rotation.x = lerp(-0.6, 0.05, back);
  b[0].updateMatrixWorld(true);
  for (const side of sides) foot(b, side, spot(point, s, side * 0.1, feet.y, feet.z - 0.03), s.yaw, -0.72 + 0.35 * (1 - legs));
  point.setFromMatrixPosition(b[6].matrixWorld).add(other.setFromMatrixPosition(b[12].matrixWorld)).multiplyScalar(0.5);
  const front = (point.x - s.x) * sin(s.yaw) + (point.z - s.z) * cos(s.yaw),
    reach = 0.57 * p.scale * p.arm,
    low = b[0].position.y + 0.2 * p.scale,
    out_ = lerp(reach * 0.93, 0.2, arms);
  spot(point, s, 0, lerp(point.y - 0.24, low, arms), front + out_);
  barAt(out.bar, s, point);
  grab(body, out.bar, 0.19);
  return { effort: 0.6, push: 0.5 * part(0, 0.15, 0.25, 0.38) };
};

const pulldown: Work = (body, { s, time, out }) => {
  const { bones: b, profile: p } = body,
    { at, hard, rest } = reps(time, 3.3, 8, 5);
  plain(body, s, gear.seat + 0.012 + 0.092 * p.scale);
  b[0].rotation.x = -0.06 - 0.14 * at;
  b[1].rotation.x = 0.06 - 0.06 * at;
  b[2].rotation.x = -0.18 * (1 - at);
  b[0].updateMatrixWorld(true);
  for (const side of sides) foot(b, side, spot(point, s, side * 0.17, sole(p), 0.38), s.yaw + side * 0.1);
  point.setFromMatrixPosition(b[6].matrixWorld).add(other.setFromMatrixPosition(b[12].matrixWorld)).multiplyScalar(0.5);
  const top = point.y + 0.47 * p.scale * p.arm;
  spot(point, s, 0, lerp(top, point.y + 0.02, at), lerp(0.13, 0.2, at));
  barAt(out.bar, s, point);
  grab(body, out.bar, 0.35, true, 0.55 * (1 - at));
  return { effort: 0.4 + 0.2 * rest, push: hard };
};

const loosen: Work = (body, { s, time }) => {
  const { bones: b, profile: p, grip } = body,
    kind = s.stretch ?? "sit";
  plain(body, s);
  // Some have a side to change. They come up for it and go down on the other one.
  const two = kind === "lunge" || kind === "quad" || kind === "side",
    t = (time + p.offset * 4) % 32,
    w = two ? smoothstep(t % 16, 0, 1.7) * (1 - smoothstep(t % 16, 14.3, 16)) : 1;
  b[0].updateMatrixWorld(true);
  planted(body, s, 0.11, 0);
  stretch(b, { kind, side: t < 16 || !two ? 1 : -1, weight: w }, time * 0.9 + p.offset, grip);
  // The stretches are for boots with studs.
  b[0].position.y += gear.mat - 0.01;
  b[0].updateMatrixWorld(true);
  // They were made for one size of body. So each flat foot near the floor comes down to the mat.
  for (const side of sides) {
    const { matrixWorld } = b[legOf(side) + 2],
      way = across.setFromMatrixColumn(matrixWorld, 2);
    point.setFromMatrixPosition(matrixWorld);
    if (Math.abs(way.y) > 0.3 * way.length() || point.y > 0.2) continue;
    point.y = gear.mat + sole(p);
    foot(b, side, point, Math.atan2(way.x, way.z));
  }
  return { effort: 0.12, push: 0 };
};

/** Half lying on the table, while the physio bends one knee. */
const table: Work = (body, { s, time }) => {
  const { bones: b, profile: p } = body,
    bend = 0.5 - 0.5 * cos(time * 0.85 + p.offset);
  plain(body, s, gear.table + 0.1 * p.scale);
  b[0].position.copy(spot(point, s, 0, b[0].position.y, -0.35));
  b[0].rotation.x = -0.88;
  b[1].rotation.x = 0.13;
  b[16].rotation.x = 0.06;
  b[2].rotation.x = 0.2;
  b[0].updateMatrixWorld(true);
  const long = 0.865 * p.leg * p.scale;
  for (const side of sides) {
    // The physio stands on his right.
    const k = side < 0 ? 0.3 + 0.7 * bend : 0;
    foot(b, side, spot(point, s, side * 0.1, gear.table + lerp(0.05, sole(p), smoothstep(k, 0, 0.5)), -0.35 + long * (1 - 0.3 * k)), s.yaw, lerp(-1.25, -0.05, smoothstep(k, 0, 0.8)));
  }
  for (const side of sides) hand(b, side, spot(point, s, side * 0.3, gear.table + 0.035, -0.37), spot(thumb, { ...s, x: 0, z: 0 }, -side * 0.5, 0, 0.85));
  body.grip.set(0.1, 0.1);
  return { effort: 0.05, push: 0.25 * bend };
};

/** The physio, with one hand under the knee and one on the ankle. */
const treat: Work = (body, { s, mate }) => {
  const { bones: b } = body;
  plain(body, s);
  b[0].rotation.x = 0.3;
  b[1].rotation.x = 0.26;
  b[16].rotation.x = 0.16;
  b[2].rotation.x = 0.1;
  b[0].position.addScaledVector(ahead.set(sin(s.yaw), 0, cos(s.yaw)), -0.06);
  b[0].position.y -= 0.03;
  b[0].updateMatrixWorld(true);
  planted(body, s, 0.15, -0.02);
  if (!mate) return { effort: 0.05, push: 0 };
  const knee = new T.Vector3(0.0, 0.0, 0.065).applyMatrix4(mate.body.bones[4].matrixWorld),
    ankle = new T.Vector3(0, 0.05, 0.05).applyMatrix4(mate.body.bones[5].matrixWorld);
  // His left hand is nearer to the one end of the table, whichever way he stands.
  const left = new T.Vector3(cos(s.yaw), 0, -sin(s.yaw)),
    first = knee.clone().sub(ankle).dot(left) > 0;
  hand(b, 1, first ? knee : ankle);
  hand(b, -1, first ? ankle : knee);
  body.grip.set(0.35, 0.35);
  return { effort: 0.05, push: 0 };
};

/** Behind the bench, with both hands under the bar but not on it. */
const guard: Work = (body, { s, time, mate }) => {
  const { bones: b } = body,
    // He goes down with the bar.
    low = mate ? 1 - smoothstep(mate.out.bar.elements[13], 0.75, 1.15) : 0;
  plain(body, s);
  b[0].position.y -= 0.1 * low;
  b[0].rotation.x = 0.16 + 0.42 * low;
  b[1].rotation.x = 0.14 + 0.12 * low;
  b[2].rotation.x = 0.3 - 0.2 * low;
  b[0].updateMatrixWorld(true);
  planted(body, s, 0.16, 0);
  if (mate) {
    const bar = point.setFromMatrixPosition(mate.out.bar).clone(),
      follows = { ...s, x: 0, z: 0 };
    for (const side of sides) {
      spot(other, follows, side * 0.14, -0.075 + 0.01 * sin(time * 2 + side), -0.02);
      hand(b, side, other.clone().add(bar));
    }
    body.grip.set(0.25, 0.25);
  }
  return { effort: 0.1, push: 0 };
};

/** Stands still with his arms at his sides, as far as anybody does: he breathes, and shifts his weight. */
export function stand(body: Body, s: Station, time: number) {
  const { bones: b, profile: p } = body,
    own = time + p.offset * 11,
    shift = sin(own * 0.31) * 0.022;
  plain(body, s);
  b[0].position.y -= 0.006;
  spot(point, s, shift, b[0].position.y, 0);
  b[0].position.copy(point);
  b[0].rotation.z = -shift * 1.2;
  b[1].rotation.set(0.05 + 0.012 * sin(own * 1.5), 0.06 * sin(own * 0.23), shift * 1.2);
  b[0].updateMatrixWorld(true);
  planted(body, s, 0.125, 0, 0.16);
}

/** Waits, or watches the others: hands on the hips, arms loose, or a clap. */
function wait(body: Body, { s, time }: Scene, leads: boolean): Strain {
  const { bones: b, profile: p, grip } = body,
    own = time + p.offset * 11;
  stand(body, s, time);
  const a = act(),
    beat = own % 26,
    swell = (from: number, to: number) => smoothstep(beat, from, from + 0.7) * (1 - smoothstep(beat, to - 0.7, to)),
    clap = leads ? swell(1, 4) : 0,
    hips = swell(6, 22);
  a.arms.forEach((arm, i) => {
    if (clap) hold(arm, "clap", clap, 0.5 + 0.5 * cos(own * 14));
    else if (hips && (i || p.offset % 1 > 0.35)) hold(arm, "hip", hips);
  });
  sides.forEach((side, i) => {
    gestureArm(b, side, a.arms[i], 1, grip);
    shrug(b[side > 0 ? 19 : 18], b[armOf(side)], side);
    b[0].updateMatrixWorld(true);
    gestureContact(b, side, a.arms[i], 1, true);
  });
  return { effort: leads ? 0.05 : 0.35, push: 0 };
}

export const moves: Record<Station["move"], Work> = {
  squat: (body, scene) => squat(body, scene, false),
  goblet: (body, scene) => squat(body, scene, true),
  ...{ deadlift, bench, curl, press, bike, row, pulldown, table, treat },
  stretch: loosen,
  spot: guard,
  rest: (body, scene) => wait(body, scene, false),
  lead: (body, scene) => wait(body, scene, true),
};
