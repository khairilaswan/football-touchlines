import * as T from "three";
import type { Identity } from "./identity";
import { placeLeg, reachHand } from "./ik";
import { soleHeight } from "./gait";

const target = new T.Vector3();
const hand = new T.Quaternion();
const targetRotation = new T.Quaternion();
const wristAngles = new T.Euler();
const { lerp, smoothstep } = T.MathUtils;

// The feet stay on the ground while the pelvis rises from the cushion.
// Solve in pelvis space so short and tall players share a row of seats.
export function benchPose(b: T.Bone[], profile: Identity, seat: number, time: number, step = 0, sway = 0) {
  const root = b[0];
  const phase = profile.offset;
  const settle = smoothstep(seat, 0.4, 0.95);
  for (const i of [3, 9]) {
    const side = i === 3 ? -1 : 1;
    const stagger = side * Math.sin(phase) * 0.065;
    // The back foot stays planted. The front boot clears the grass once
    // on the way out and once on return as the manager shifts forward.
    const lift = side === 1 ? 0.064 * Math.sin(Math.PI * step) : 0;
    target.set(
      side * lerp(0.145, 0.19 + 0.025 * Math.cos(phase), seat) + sway / profile.scale,
      soleHeight(0) + lift - root.position.y / profile.scale,
      lerp(0.01, 0.425 + stagger, seat) + side * 0.17 * step / profile.scale,
    );
    placeLeg(b[i], b[i + 1], b[i + 2], target, 0, side * (0.08 + 0.09 * seat));
    if (!settle) continue;
    // Anchor each wrist to its own thigh. Some players rest nearer their
    // knees, some bring their wrists close together. Never target a neighbour.
    const together = 0.5 + 0.5 * Math.sin(phase * 3.7 + 0.52 * side);
    const ease = Math.sin(time * 0.83 + phase + side);
    target.set(side * (0.064 - 0.078 * together), -0.39 + 0.125 * together - 0.015 * ease, 0.12 + together * 0.026);
    b[i].localToWorld(target);
    const wrist = b[i + 5];
    reachHand(b[i + 3], b[i + 4], wrist, target, side, settle, true);
    // Orient the hands in pelvis space, independently of elbow twist.
    // +Z is forward. Roll the thumb towards the inside of each knee.
    hand.setFromEuler(wristAngles.set(-0.89 - 0.48 * together + 0.05 * ease, -side * (0.06 + 0.32 * together), 0, "YXZ"));
    hand.premultiply(root.quaternion);
    // Share pronation between the forearm and hand. Putting the entire
    // rotation on the wrist pinches the sleeve at the skinning seam.
    b[i + 4].rotateY(-side * 0.89 * settle);
    b[i + 4].getWorldQuaternion(targetRotation).invert().multiply(hand);
    wrist.quaternion.slerp(targetRotation, settle);
    wrist.rotateY(-side * (1.03 + 0.24 * together) * settle);
    // A short arm reaching across a knee can otherwise put the wrist
    // into deep flexion. Keep a soft continuation of the forearm.
    const angle = 2 * Math.acos(Math.min(1, Math.abs(wrist.quaternion.w)));
    if (angle > 0.74) wrist.quaternion.slerp(targetRotation.identity(), 1 - 0.74 / angle);
  }
}

// Both grips move with the board. Keep it at chest height while showing
// a number, low at the waist otherwise.
export function holdBoard(b: T.Bone[], board: T.Object3D) {
  for (const i of [6, 12]) {
    const side = i === 6 ? -1 : 1;
    target.set(-side * 0.29, -0.07, 0.054);
    board.localToWorld(target);
    reachHand(b[i], b[i + 1], b[i + 2], target, side, 1, true);
    b[i + 2].rotateY(-side * 0.35);
  }
}
