import * as T from "three";
import { palmReach } from "../../screens/career/live/three/ik";
import type { Exercise, Stretch } from "./drills";

// Stretches of the match players, laid over how they stand. The angles only
// give the shape. Afterwards the body comes down until its lowest part is on
// the grass, so that they fit every build.

type Leg = [forward: number, out: number, knee: number, ankle: number];
interface Shape {
  /** How far the pelvis and the back above it lean forward. */
  pelvis: number;
  back: number;
  /** The leg at work and the other one. */
  leg: Leg;
  other: Leg;
  /** Where each hand goes: to the ankle, the shin or the knee of a leg, or out to the side for balance. The one on the side of the leg at work first. */
  hands: [Hold, Hold];
}
type Hold = "ankle" | "shin" | "knee" | "other ankle" | "out" | "ground";

const shapes: Record<Exercise, Shape> = {
  quad: { pelvis: 0.05, back: 0, leg: [0.14, 0.02, 2.2, 0.55], other: [-0.06, 0.03, 0.03, 0], hands: ["ankle", "out"] },
  lunge: { pelvis: 0.04, back: 0.1, leg: [-1.22, 0.08, 1.42, -0.18], other: [0.58, 0.04, 0.46, -0.2], hands: ["knee", "out"] },
  side: { pelvis: 0.42, back: 0.25, leg: [-1.42, 0.42, 1.6, -0.55], other: [-0.42, 0.78, 0.02, 0.1], hands: ["knee", "other ankle"] },
  toes: { pelvis: 1.02, back: 0.95, leg: [-1.04, 0.09, 0.05, 0], other: [-1.04, 0.09, 0.05, 0], hands: ["ankle", "ankle"] },
  sit: { pelvis: 0.12, back: 0.72, leg: [-1.63, 0.1, 0.06, 0], other: [-1.63, 0.1, 0.06, 0], hands: ["shin", "shin"] },
  straddle: { pelvis: 0.1, back: 0.55, leg: [-1.58, 0.56, 0.04, 0], other: [-1.58, 0.56, 0.04, 0], hands: ["shin", "shin"] },
  back: { pelvis: -1.5, back: 0.08, leg: [-2.0, 0.06, 2.15, 0.2], other: [-0.02, 0.07, 0.05, 0.35], hands: ["shin", "shin"] },
};
const onGround = (kind: Exercise) => kind === "sit" || kind === "straddle" || kind === "back";

const turn = new T.Quaternion(),
  euler = new T.Euler(),
  point = new T.Vector3(),
  up = new T.Vector3(0, 1, 0);
const mix = (bone: T.Bone, x: number, y: number, z: number, weight: number, order: T.EulerOrder = "ZXY") =>
  bone.quaternion.slerp(turn.setFromEuler(euler.set(x, y, z, order)), weight);

/** Put a body in a stretch. The bones already have their places for this picture. */
export function stretch(bones: T.Bone[], { kind, side, weight }: Stretch, breath: number, grip?: T.Vector2) {
  if (weight <= 0) return;
  const shape = shapes[kind],
    root = bones[0];
  const w = weight,
    // A little deeper with each breath out.
    ease = 0.04 * Math.sin(breath);
  const yaw = 2 * Math.atan2(root.quaternion.y, root.quaternion.w);
  mix(root, shape.pelvis, yaw, 0, w, "YXZ");
  // Over the leg at work, in those where the legs are apart.
  const over = kind === "straddle" ? 0.5 * side : 0;
  mix(bones[1], shape.back * 0.6 + ease, over, 0, w);
  mix(bones[16], shape.back * 0.4 + ease, over * 0.4, 0, w);
  mix(bones[17], -0.12 * shape.back, 0, 0, w);
  mix(bones[2], kind === "back" ? 0.25 : -0.2 * shape.back, 0, 0, w);
  for (const s of [1, -1] as const) {
    const at = s === 1 ? 9 : 3,
      [forward, out, knee, ankle] = s === side ? shape.leg : shape.other;
    mix(bones[at], forward, 0, s * out, w);
    mix(bones[at + 1], knee, 0, 0, w);
    mix(bones[at + 2], ankle, 0, 0, w);
    mix(bones[s === 1 ? 21 : 20], kind === "lunge" && s !== side ? -0.5 : 0, 0, 0, w);
  }
  root.updateMatrixWorld(true);
  // Down, or up, until the lowest point touches the grass.
  let floor = Infinity;
  const touch = (bone: T.Bone, x: number, y: number, z: number) => {
    floor = Math.min(floor, point.set(x, y, z).applyMatrix4(bone.matrixWorld).y);
  };
  for (const at of [3, 9]) {
    touch(bones[at + 2], 0, -0.079, -0.05);
    touch(bones[at + 2], 0, -0.079, 0.13);
    touch(bones[at + 1], 0, 0, 0.055);
  }
  if (onGround(kind)) {
    touch(root, 0.08, -0.07, -0.1);
    touch(root, 0.08, -0.12, -0.02);
    touch(bones[16], 0.1, 0.12, -0.11);
  }
  root.position.y -= floor * w;
  root.updateMatrixWorld(true);
  for (const s of [1, -1] as const) {
    const at = s === 1 ? 12 : 6,
      [shoulder, elbow, wrist] = bones.slice(at, at + 3),
      hold = shape.hands[s === side ? 0 : 1];
    if (hold === "out") {
      mix(shoulder, kind === "quad" ? -0.2 : -0.1, 0, s * (kind === "quad" ? 1.1 : 0.25), w);
      mix(elbow, -0.3, 0, 0, w);
      mix(wrist, 0, 0, 0, w);
      continue;
    }
    // Each hand to its own leg, or both to the leg at work.
    const both = kind === "back" || kind === "straddle";
    const leg = hold === "other ankle" ? -side : both ? side : s,
      j = leg === 1 ? 9 : 3;
    const shin = bones[j + 1],
      ankle = bones[j + 2];
    point.setFromMatrixPosition(ankle.matrixWorld);
    if (hold === "shin") point.lerp(new T.Vector3().setFromMatrixPosition(shin.matrixWorld), kind === "back" ? 0.72 : 0.22);
    if (hold === "knee") point.setFromMatrixPosition(shin.matrixWorld);
    const lift = kind === "quad" ? -0.02 : hold === "knee" ? 0.075 : 0.07;
    if (kind === "back") point.addScaledVector(new T.Vector3().setFromMatrixColumn(shin.matrixWorld, 2).normalize(), 0.07);
    else point.addScaledVector(up, lift);
    point.addScaledVector(new T.Vector3().setFromMatrixColumn(root.matrixWorld, 0).normalize(), s * (both ? 0.05 : 0.02));
    palmReach(shoulder, elbow, wrist, point, s, w);
    grip?.setComponent(s === 1 ? 1 : 0, T.MathUtils.lerp(grip.getComponent(s === 1 ? 1 : 0), 0.4, w));
  }
}
