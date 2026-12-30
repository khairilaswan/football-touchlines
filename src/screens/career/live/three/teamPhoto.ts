import * as T from "three";
import { PRESS } from "./capture";
import { soleHeight } from "./gait";
import type { Identity } from "./identity";
import { armOf, bendLimb, legOf, turnHand } from "./limbs";
import { randomStream } from "./surfaces";

// The team picture before kick-off: six at the back with their arms round each
// other, five in front. The front row squats and kneels, or bends forward with
// the hands on the thighs. Lengths are metres on a player of the rig's own
// size, seen from the spot under them: x to their left, z to the camera.

const { sin, atan2, max } = Math;
const { lerp, clamp } = T.MathUtils;

/** Where the two teams pose: metres either side of halfway, and in from the touchline to the back row. */
export const PHOTO = { apart: 4.85, back: 6 };

type Three = readonly [number, number, number];
export type Posture = "squat" | "kneel" | "bend";
/** What the arms do: hands folded or hanging between the knees, one of them on a knee, or an arm round a team-mate. */
export type Rest = "folded" | "hanging" | "knee" | "thighs" | "mate";
export interface Seat {
  posture: Posture;
  rest: Rest;
  /** The side of the knee that is up, or of the hand on the knee. */
  lead: 1 | -1;
  /** Metres from the middle of the row. */
  x: number;
}

/** Who does what in the front row, from one side to the other. No two neighbours sit alike. */
export function frontRow(count: number, club: number): Seat[] {
  const random = randomStream(Math.imul(club + 1, 7919) ^ 0x3d);
  const lead = () => (random() < 0.5 ? -1 : 1) as 1 | -1;
  const seats: Omit<Seat, "x">[] = [];
  if (club % 3 === 0) {
    // Bent forward. The two at the ends lay an arm round the player beside them.
    const ends = count > 3;
    for (let k = 0; k < count; k++) {
      const end = ends && (k === 0 || k === count - 1);
      seats.push({ posture: "bend", rest: end ? "mate" : "thighs", lead: end ? (k ? 1 : -1) : lead() });
    }
  } else {
    // One or two on a knee, each with an arm round the player nearer the middle.
    const middle = (count - 1) / 2,
      kneelers = club % 2 ? [Math.floor(middle)] : [1, count - 2];
    const squats: Rest[] = random() < 0.5 ? ["folded", "knee", "hanging"] : ["hanging", "folded", "knee"];
    let next = 0;
    for (let k = 0; k < count; k++) {
      if (kneelers.includes(k) && count > 2) {
        const mate = k < middle ? 1 : k > middle ? -1 : lead();
        // The arm goes round the team-mate on the side of the knee that is down.
        seats.push({ posture: "kneel", rest: "mate", lead: -mate as 1 | -1 });
      } else seats.push({ posture: "squat", rest: squats[next++ % 3], lead: lead() });
    }
  }
  let x = 0;
  const places = seats.map((seat, k) => {
    if (k) x += seat.posture === "bend" ? 0.56 : seat.posture === "kneel" || seats[k - 1].posture === "kneel" ? 0.59 : 0.7;
    return { ...seat, x };
  });
  return places.map((seat) => ({ ...seat, x: seat.x - x / 2 }));
}

const origin = new T.Vector3(),
  point = new T.Vector3(),
  pole = new T.Vector3(),
  local = new T.Vector3(),
  knee = new T.Vector3(),
  hipAt = new T.Vector3(),
  q = new T.Quaternion(),
  held = new T.Quaternion(),
  turned = new T.Quaternion(),
  euler = new T.Euler(),
  up = new T.Vector3(0, 1, 0);
let size = 1,
  heading = 0;
/** From a player's own metres to the pitch. */
const spot = (x: number, y: number, z: number) => point.set(x, y, z).multiplyScalar(size).applyQuaternion(turned).add(origin);
const way = (x: number, y: number, z: number) => pole.set(x, y, z).applyQuaternion(turned);
/** And back again. */
const own = (v: T.Vector3) => v.sub(origin).applyQuaternion(q.copy(turned).invert()).divideScalar(size);

function stand(p: Identity, x: number, z: number, yaw: number) {
  origin.set(x, 0, z);
  size = p.scale;
  heading = yaw;
  turned.setFromAxisAngle(up, yaw);
}

/** Plant a boot, with the heel up by `heel` radians and the toes out by `open`, and point the knee along the pole. */
function foot(bones: T.Bone[], side: number, x: number, z: number, heel: number, open: number, towards: Three) {
  const [hip, shin, ankle] = legOf(bones, side);
  bendLimb(hip, shin, ankle, spot(side * x, soleHeight(heel) - PRESS, z), way(side * towards[0], towards[1], towards[2]), 1);
  held.setFromEuler(euler.set(heel, heading + side * open, 0, "YXZ"));
  ankle.quaternion.copy(shin.getWorldQuaternion(q).invert().multiply(held));
  // The toes stay flat on the grass under a raised heel.
  bones[side === 1 ? 21 : 20].rotation.x = -0.75 * heel;
}

/** Lean the trunk by a total angle, shared between hips, waist and chest, and keep the eyes on the camera. */
function trunk(bones: T.Bone[], hips: Three, lean: number, share: Three, twist: number, tilt: number, face: number) {
  const [root, spine, head] = bones;
  root.position.copy(spot(...hips));
  root.rotation.set(lean * share[0], heading, 0, "YXZ");
  spine.rotation.set(lean * share[1], 0.4 * twist, 0.5 * tilt);
  bones[16].rotation.set(lean * share[2], 0.6 * twist, 0.5 * tilt);
  bones[17].rotation.set(-0.46 * lean, 0.45 * (face - twist), -0.4 * tilt);
  head.rotation.set(-0.5 * lean + 0.02, 0.55 * (face - twist), -0.5 * tilt, "YXZ");
}

/** Legs and trunk of somebody in the front row. The arms follow once everybody is down. */
export function settle(bones: T.Bone[], p: Identity, seat: Seat, x: number, z: number, face: number, time: number) {
  const random = randomStream(p.seed ^ 0x71),
    vary = random(),
    other = random() - 0.5;
  const { posture, lead } = seat,
    leg = p.leg,
    breath = 0.012 * sin(time * 1.7 + p.offset * 6);
  for (const bone of bones) if (bone !== bones[15]) bone.rotation.set(0, 0, 0);
  stand(p, x, z, 0.1 * other + 0.35 * face);
  const look = 0.65 * face;
  if (posture === "squat") {
    // On the haunches: hips between the heels, knees as wide as the shoulders.
    // They lean forward until the elbows come to rest on the thighs.
    let lean = 0.56;
    for (let k = 0; k < 5; k++) {
      trunk(bones, [0, 0.4 * leg, -0.15 * leg], lean, [0.42, 0.34, 0.24], 0.08 * other, 0, look);
      for (const side of [-1, 1]) {
        const front = side === lead;
        foot(bones, side, 0.185 + 0.02 * vary, front ? 0.04 : -0.03, front ? 0.08 : 0.42, 0.42, [0.34, 0.42, 0.88]);
      }
      bones[0].updateMatrixWorld(true);
      const [shoulder, forearm] = armOf(bones, 1);
      const gap = elbowRest(bones, p, 1).distanceTo(knee.setFromMatrixPosition(shoulder.matrixWorld)) / shoulder.getWorldScale(hipAt).y - forearm.position.length();
      lean = clamp(lean + 1.6 * (gap - 0.004), 0.36, 0.86);
    }
    bones[1].rotation.x += 0.5 * breath;
    bones[16].rotation.x += 0.5 * breath;
  } else if (posture === "kneel") {
    const lean = 0.34 + 0.08 * vary + breath;
    trunk(bones, [0, 0.055 + 0.385 * leg, -0.15 * leg], lean, [0.3, 0.4, 0.3], -0.12 * lead, 0, look);
    foot(bones, lead, 0.17, 0.31 * leg, 0, 0.2, [0.12, 0.6, 0.8]);
    foot(bones, -lead, 0.12, -0.38 * leg, 1.15, 0.04, [0.12, -0.75, 0.65]);
  } else {
    const lean = lerp(0.88, 1.03, vary) + breath;
    trunk(bones, [0, 0.885 * leg, -0.17], lean, [0.6, 0.22, 0.18], 0.06 * other, 0, look);
    for (const side of [-1, 1]) foot(bones, side, 0.185 + 0.02 * vary, 0.02 * side * lead, 0, 0.2, [0.1, 0.1, 1]);
  }
  bones[0].updateMatrixWorld(true);
}

/** Somebody on their feet: both boots flat on the grass where they are, and the knees almost straight. */
export function standTall(bones: T.Bone[], p: Identity) {
  const [root] = bones,
    S = p.scale,
    leg = 0.87 * p.leg * S,
    sole = (soleHeight(0) - PRESS) * S;
  root.updateMatrixWorld(true);
  const boots = [-1, 1].map((side) => {
    const [hip, , ankle] = legOf(bones, side),
      e = ankle.matrixWorld.elements;
    const at = new T.Vector3().setFromMatrixPosition(ankle.matrixWorld);
    hipAt.setFromMatrixPosition(hip.matrixWorld);
    // As high as the straighter leg goes with a little give in the knee.
    const high = sole + Math.sqrt(max(0.1, (0.996 * leg) ** 2 - (at.x - hipAt.x) ** 2 - (at.z - hipAt.z) ** 2)) - hipAt.y;
    return { side, at: at.setY(sole), yaw: atan2(e[8], e[10]), high };
  });
  root.position.y += Math.min(...boots.map((b) => b.high));
  root.updateMatrixWorld(true);
  for (const { side, at, yaw } of boots) {
    const [hip, shin, ankle] = legOf(bones, side);
    bendLimb(hip, shin, ankle, at, pole.set(sin(yaw), 0, Math.cos(yaw)), 1);
    ankle.quaternion.copy(shin.getWorldQuaternion(q).invert().multiply(held.setFromAxisAngle(up, yaw)));
    bones[side === 1 ? 21 : 20].rotation.x = 0;
  }
  root.updateMatrixWorld(true);
}

/** A wrist gives about sixty degrees. Past that the hand follows the forearm. */
function easeWrist(bones: T.Bone[], side: number) {
  const turn = armOf(bones, side)[2].quaternion,
    angle = 2 * Math.acos(clamp(Math.abs(turn.w), 0, 1));
  if (angle > 1.05) turn.slerp(q.identity(), 1 - 1.05 / angle);
}
/** Turn the hand by directions in the player's own frame. */
function aimHand(bones: T.Bone[], side: number, fingers: Three, palm: Three) {
  turnHand(bones, side, 1, heading, [side * fingers[0], fingers[1], fingers[2]], [side * palm[0], palm[1], palm[2]]);
  easeWrist(bones, side);
}

const nearA = new T.Vector3(),
  nearB = new T.Vector3(),
  u1 = new T.Vector3(),
  u2 = new T.Vector3(),
  u3 = new T.Vector3();
/** The nearest points of two bones, as shares of their length. */
function nearest(a0: T.Vector3, a1: T.Vector3, b0: T.Vector3, b1: T.Vector3) {
  u1.subVectors(a1, a0);
  u2.subVectors(b1, b0);
  u3.subVectors(a0, b0);
  const a = u1.dot(u1),
    e = u2.dot(u2),
    f = u2.dot(u3),
    b = u1.dot(u2),
    c = u1.dot(u3);
  let s = clamp((b * f - c * e) / max(1e-6, a * e - b * b), 0, 1);
  const t = clamp((b * s + f) / e, 0, 1);
  s = clamp((b * t - c) / a, 0, 1);
  nearA.copy(a0).addScaledVector(u1, s);
  nearB.copy(b0).addScaledVector(u2, t);
  return [s, t] as const;
}

/** How thick the legs are beside the rig's own. */
const thickness = (p: Identity) => 1 + 0.12 * max(0, p.morphs.mass) + 0.08 * max(0, p.morphs.muscle);

/** Where an elbow rests: on top of the thigh, a hand behind the knee. */
function elbowRest(bones: T.Bone[], p: Identity, side: number) {
  const [hip, shin] = legOf(bones, side);
  hipAt.setFromMatrixPosition(hip.matrixWorld);
  knee.setFromMatrixPosition(shin.matrixWorld);
  const rest = new T.Vector3().lerpVectors(hipAt, knee, 0.76);
  rest.y += (0.085 * thickness(p) + 0.045) * size;
  return rest;
}

/** The smallest share from 0 to 1 that will do. Halving keeps it steady from one frame to the next. */
function least(fits: (share: number) => boolean) {
  if (fits(0)) return 0;
  let low = 0,
    high = 1;
  for (let k = 0; k < 12; k++) {
    const middle = (low + high) / 2;
    if (fits(middle)) high = middle;
    else low = middle;
  }
  fits(high);
  return high;
}

const ends = [0, 1, 2, 3].map(() => new T.Vector3());
/**
 * Rest an arm on the thigh of the same side: the elbow above the knee, and the
 * hand towards `target` between the knees. The forearm lies on the legs, not in them.
 */
function restOn(bones: T.Bone[], p: Identity, side: number, target: T.Vector3) {
  const [shoulder, forearm, wrist] = armOf(bones, side),
    bulk = thickness(p);
  const [from, thigh, under, wristAt] = ends;
  shoulder.updateWorldMatrix(true, false);
  from.setFromMatrixPosition(shoulder.matrixWorld);
  const scale = shoulder.getWorldScale(u1).y,
    upper = forearm.position.length() * scale,
    lower = wrist.position.length() * scale;
  const elbow = elbowRest(bones, p, side);
  elbow.sub(from).setLength(upper).add(from);
  const straight = new T.Vector3().subVectors(target, elbow).normalize();
  /** How far the forearm is inside a thigh when the hand is raised by `lift`. */
  const inside = (lift: number) => {
    wristAt.copy(straight);
    wristAt.y += lift;
    wristAt.setLength(lower).add(elbow);
    let deep = -1;
    for (const e of [-1, 1]) {
      const [h, s] = legOf(bones, e);
      const [u, v] = nearest(elbow, wristAt, thigh.setFromMatrixPosition(h.matrixWorld), under.setFromMatrixPosition(s.matrixWorld));
      if (u > 0.05) deep = max(deep, (lerp(0.045, 0.028, u) + lerp(0.1, 0.066, v) * bulk) * size - nearA.distanceTo(nearB));
    }
    return deep;
  };
  // A forearm sinks a centimetre into the thigh it rests on.
  least((lift) => inside(lift) < 0.012);
  collarbone(bones, side, 0);
  bendLimb(shoulder, forearm, wrist, wristAt, elbow.sub(from), -1);
}
const collarbone = (bones: T.Bone[], side: number, lift: number) => armOf(bones, side)[3].rotation.set(0, 0, side * lift);

function reach(bones: T.Bone[], side: number, target: T.Vector3, elbow: T.Vector3, lift = 0) {
  const [shoulder, forearm, wrist] = armOf(bones, side);
  collarbone(bones, side, lift);
  return bendLimb(shoulder, forearm, wrist, target, elbow, -1);
}

/** A hand laid on the front of the thigh, as near to the knee as the arm goes, with the elbow a little bent. */
function onThigh(bones: T.Bone[], p: Identity, side: number, from: number, rise: number) {
  const [hip, shin] = legOf(bones, side),
    [shoulder, forearm, wrist] = armOf(bones, side);
  hipAt.setFromMatrixPosition(hip.matrixWorld);
  knee.setFromMatrixPosition(shin.matrixWorld);
  local.setFromMatrixPosition(shoulder.matrixWorld);
  const arm = (forearm.position.length() + wrist.position.length()) * shoulder.getWorldScale(pole).y;
  // Off the bone, out of the front of the thigh.
  const front = pole.set(0, 0, 1).transformDirection(hip.matrixWorld).clone(),
    along = new T.Vector3().subVectors(knee, hipAt).normalize();
  const place = (share: number) => {
    const u = lerp(from, 0.65, share);
    return point.lerpVectors(knee, hipAt, u).addScaledVector(front, (rise + (0.07 + 0.11 * u) * thickness(p)) * size);
  };
  least((share) => place(share).distanceTo(local) < 0.965 * arm);
  return { target: point.clone(), along };
}

export type Mate = { bones: T.Bone[]; build: Identity };
/** Lay the arms of the front row to rest. `mates` are the players on the right (-1) and the left (1). */
export function restArms(bones: T.Bone[], p: Identity, seat: Seat, mates: Partial<Record<1 | -1, Mate>>): [number, number] {
  const curl: [number, number] = [0.3, 0.3];
  const bend = (side: number, to: number) => (curl[side === 1 ? 1 : 0] = to);
  const { x, z } = bones[0].position;
  // The frame that `settle` used.
  const yaw = atan2(bones[0].matrixWorld.elements[8], bones[0].matrixWorld.elements[10]);
  stand(p, x, z, yaw);
  const knees = [-1, 1].map((side) => own(new T.Vector3().setFromMatrixPosition(legOf(bones, side)[1].matrixWorld)));
  const kneeOf = (side: number) => knees[side === 1 ? 1 : 0];
  for (const side of [-1, 1] as const) {
    const mate = mates[side];
    if (seat.rest === "mate" && side === -seat.lead && mate) {
      if (seat.posture === "bend") drape(bones, mate, side);
      else embrace(bones, mate.bones, mate.build, side, "over");
      bend(side, seat.posture === "bend" ? 0.05 : 0.2);
      stand(p, x, z, yaw);
      continue;
    }
    if (seat.posture === "squat" && !(seat.rest === "knee" && side === seat.lead)) {
      // The forearm rests on the thigh, and the hand hangs or folds between the knees.
      const k = kneeOf(side),
        ahead = max(kneeOf(1).z, kneeOf(-1).z),
        folded = seat.rest === "folded";
      const target = folded
        ? spot(side * 0.07, k.y + 0.035 + 0.012 * side, ahead + 0.05 + 0.018 * side).clone()
        : spot(side * 0.085, k.y + 0.02, ahead + 0.02 + 0.03 * side * seat.lead).clone();
      restOn(bones, p, side, target);
      if (folded) aimHand(bones, side, [-0.8, -0.5, 0.35], [-0.35, -0.25, -0.9]);
      else aimHand(bones, side, [-0.22, -0.92, 0.32], [-0.55, 0, -0.85]);
      bend(side, folded ? 0.5 : 0.36);
      continue;
    }
    // A hand on the thigh or over the knee.
    const { target, along } = onThigh(bones, p, side, seat.posture === "squat" ? 0.12 : side === seat.lead ? 0.14 : 0.24, seat.posture === "bend" ? 0.032 : 0.02);
    reach(bones, side, target, way(side * 0.75, -0.1, -0.65), 0);
    const down = along.clone().applyQuaternion(q.copy(turned).invert());
    aimHand(bones, side, [side * down.x - 0.3, down.y - 0.12, down.z], seat.posture === "bend" ? [-0.1, -0.25, -0.96] : [0, -0.95, -0.3]);
    bend(side, seat.posture === "bend" ? 0.24 : 0.14);
  }
  return curl;
}

/** In a forward lean, drape the hand over the near shoulder. Reaching for the
 * far one with a chest-relative elbow pole sends the elbow up beside the ear. */
function drape(bones: T.Bone[], mate: Mate, side: number) {
  const [shoulder] = armOf(mate.bones, -side),
    chest = mate.bones[16].getWorldQuaternion(q);
  // The wrist sits just behind the shoulder cap. Follow the slope of the
  // shirt as the other player breathes, but keep the elbow back and low.
  const target = local.set(side * 0.015, 0.077, -0.09)
    .multiplyScalar(mate.build.scale * thickness(mate.build))
    .applyQuaternion(chest)
    .add(point.setFromMatrixPosition(shoulder.matrixWorld));
  reach(bones, side, target, pole.set(-side * 0.15, -0.3, -1), 0.08);
  const fingers = local.set(side * 0.1, 0.36, 1).applyQuaternion(chest),
    palm = point.set(side * 0.54, -1, 0.3).applyQuaternion(chest);
  turnHand(bones, side, 1, 0, fingers.toArray(), palm.toArray());
  easeWrist(bones, side);
}

/**
 * An arm round the team-mate on this side, always behind them: `over` their
 * shoulders with the hand on the far one, or `under`, low across the back.
 */
export function embrace(bones: T.Bone[], mate: T.Bone[], build: Identity, side: number, kind: "over" | "under") {
  const chest = mate[16],
    more = thickness(build) - 1;
  const target = kind === "over" ? local.set(side * 0.105, 0.356 + 0.1 * more, -0.1 - 0.2 * more) : local.set(-side * 0.01, -0.045, -0.17 - 0.2 * more);
  target.applyMatrix4(chest.matrixWorld);
  const own = bones[16].getWorldQuaternion(new T.Quaternion()),
    theirs = chest.getWorldQuaternion(new T.Quaternion());
  reach(bones, side, target.clone(), pole.set(0, kind === "over" ? -0.1 : -0.35, -1).applyQuaternion(own), kind === "over" ? 0.16 : 0);
  const fingers = kind === "over" ? local.set(side * 0.6, -0.1, 0.8) : local.set(side, 0.05, 0.06);
  fingers.applyQuaternion(theirs);
  const palm = (kind === "over" ? point.set(-side * 0.1, -1, -0.12) : point.set(0, 0, 1)).applyQuaternion(theirs);
  turnHand(bones, side, 1, 0, [fingers.x, fingers.y, fingers.z], [palm.x, palm.y, palm.z]);
  easeWrist(bones, side);
}

/** Metres across the shoulders, with the arm of the player beside them behind. */
export const breadth = ({ scale, morphs }: Identity) =>
  scale * (0.54 + 0.055 * max(0, morphs.shoulders) + 0.04 * max(0, morphs.mass) + 0.03 * max(0, morphs.muscle));

/** Which way somebody `x` metres from the middle turns the face to the camera. */
export const towardsLens = (x: number, back = PHOTO.back) => clamp(atan2(-x, back - 1), -0.5, 0.5);
