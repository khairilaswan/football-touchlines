import * as T from "three";
import type { Identity } from "./identity";
import { soleHeight, armCycle, stepPose, strideShape, supportLength, landingDrop } from "./gait";
import { placeLeg } from "./ik";
import { ease } from "./motion";

const foot = new T.Vector3();
// Walkouts and warm-ups use a path rather than a replay track. Derive
// phase from total distance so a camera cut cannot restart the gait.
export function followPath(
  mesh: T.SkinnedMesh,
  profile: Identity,
  x: number,
  z: number,
  yaw: number,
  distance: number,
  speed: number,
  jogging: boolean,
) {
  const b = mesh.skeleton.bones;
  const [root, spine, head] = b;
  const { movement, scale } = profile;
  const weight = ease(speed / 1.2);
  const length = (jogging ? 1.93 : 1.51) * profile.stride * movement.rhythm;
  const phase = movement.phase + distance / (length * scale);
  const angle = 2 * Math.PI * phase;
  const shape = strideShape(movement, jogging ? 0.45 * ease(speed / 2.5) : 0);
  const stance = angle - Math.PI * supportLength(length, shape.run);
  const shift = shape.sway * Math.cos(stance) * weight;
  const height =
    profile.hips -
    0.017 -
    (0.038 + landingDrop(profile.leg, length, shape.run, angle)) * weight +
    shape.bounce * Math.cos(2 * stance) * weight * (jogging ? -1 : 1);
  root.position.set(x + Math.cos(yaw) * shift, height * scale, z - Math.sin(yaw) * shift);
  const twist = Math.cos(angle) * weight;
  root.rotation.set(0, yaw - 0.075 * twist, 0, "YXZ");
  spine.rotation.set(0.045 + profile.posture * 0.5 + shape.run * 0.18, 0.15 * twist, 0.038 * twist);
  head.rotation.set(-0.04, -0.075 * twist + 0.16 * Math.sin(phase * 1.81), 0);
  for (const n of [16, 17, 18, 19]) b[n].rotation.set(0, 0, 0);
  for (const i of [3, 9]) {
    const side = i === 3 ? -1 : 1;
    const step = stepPose(phase + (side === 1 ? 0 : 0.5), length, shape);
    const pitch = step.pitch * weight;
    const y = soleHeight(pitch) + step.lift * weight;
    foot.set(side * shape.width - shift / scale, y - height, step.forward * weight);
    foot.applyAxisAngle(up, yaw - root.rotation.y);
    placeLeg(b[i], b[i + 1], b[i + 2], foot, pitch, yaw - root.rotation.y + side * 0.05);
    b[side === 1 ? 21 : 20].rotation.x = -0.5 * Math.max(0, pitch);
    const arm = armCycle(angle, shape, side, profile.preferred * movement.asymmetry);
    b[i + 3].rotation.set(
      0.06 + arm.pitch * profile.swing * weight + 0.27 * shape.run,
      (0.12 - arm.inward * weight) * side,
      side * (0.16 + arm.out * weight),
      "ZXY",
    );
    b[i + 4].rotation.set(-0.24 + (arm.elbow + 0.24) * weight, 0, -side * arm.inward * weight);
    b[i + 5].rotation.set(arm.wrist * weight, 0, 0);
  }
  mesh.boundingSphere!.center.copy(root.position);
}
const up = new T.Vector3(0, 1, 0);
