import * as T from "three";

// Arms and legs posed by where the hand or the boot goes. The knee and the
// elbow are hinges: the pole says which way they point, and the thigh and the
// upper arm turn with them, as they do on a real body.

const { abs, atan2, sin, cos, sqrt, acos, PI } = Math;
const { clamp } = T.MathUtils;

const joint = new T.Vector3(),
  axis = new T.Vector3(),
  off = new T.Vector3(),
  ax = new T.Vector3(),
  ay = new T.Vector3(),
  az = new T.Vector3(),
  size = new T.Vector3(),
  q = new T.Quaternion(),
  held = new T.Quaternion(),
  frame = new T.Quaternion(),
  basis = new T.Matrix4(),
  up = new T.Vector3(0, 1, 0);

/** Shoulder, elbow, wrist and collarbone. `side` is 1 for the left and -1 for the right. */
export const armOf = (bones: T.Bone[], side: number) => {
  const i = side === 1 ? 12 : 6;
  return [bones[i], bones[i + 1], bones[i + 2], bones[side === 1 ? 19 : 18]] as const;
};
/** Hip, knee and ankle. */
export const legOf = (bones: T.Bone[], side: number) => {
  const i = side === 1 ? 9 : 3;
  return [bones[i], bones[i + 1], bones[i + 2]] as const;
};

/**
 * Bring the end of a limb to a point in the world. The knee points along
 * `pole` and the elbow does too: `flex` is 1 for a knee, which folds the shin
 * back, and -1 for an elbow, which folds the forearm forward. Returns how far
 * short a straight limb falls.
 */
export function bendLimb(upper: T.Bone, lower: T.Bone, end: T.Bone, target: T.Vector3, pole: T.Vector3, flex: 1 | -1) {
  upper.updateWorldMatrix(true, false);
  joint.setFromMatrixPosition(upper.matrixWorld);
  const scale = upper.getWorldScale(size).y;
  const a = lower.position.length() * scale,
    b = end.position.length() * scale;
  axis.subVectors(target, joint);
  const far = axis.length(),
    most = (a + b) * 0.998;
  // An elbow eases into a straight arm. Near full length it would jump by centimetres for every millimetre of reach.
  const soft = flex < 0 ? 0.035 * (a + b) : 0,
    start = most - soft;
  const reach = clamp(soft && far > start ? most - soft * Math.exp((start - far) / soft) : far, abs(a - b) + 0.03, most);
  axis.normalize();
  const along = (a * a - b * b + reach * reach) / (2 * reach);
  off.copy(pole).addScaledVector(axis, -pole.dot(axis)).normalize();
  // From the joint to the knee or the elbow.
  ay.copy(axis).multiplyScalar(along).addScaledVector(off, sqrt(Math.max(0, a * a - along * along))).normalize();
  az.copy(off).addScaledVector(ay, -off.dot(ay)).normalize().multiplyScalar(flex);
  ay.negate();
  ax.crossVectors(ay, az);
  held.setFromRotationMatrix(basis.makeBasis(ax, ay, az));
  upper.quaternion.copy(upper.parent!.getWorldQuaternion(q).invert().multiply(held));
  lower.quaternion.setFromAxisAngle(ax.set(1, 0, 0), flex * (PI - acos(clamp((a * a + b * b - reach * reach) / (2 * a * b), -1, 1))));
  end.quaternion.identity();
  upper.updateWorldMatrix(false, true);
  return far - reach;
}

/** Point the fingers and face the palm, both given in a frame that is turned by `heading`. The forearm shares the twist. */
export function turnHand(
  bones: T.Bone[],
  side: number,
  w: number,
  heading: number,
  fingers: readonly [number, number, number],
  palm: readonly [number, number, number],
) {
  if (w <= 0) return;
  const [shoulder, elbow, wrist] = armOf(bones, side);
  ay.set(...fingers).normalize().negate();
  ax.set(...palm).multiplyScalar(-side);
  ax.addScaledVector(ay, -ax.dot(ay)).normalize();
  az.crossVectors(ax, ay);
  held.setFromRotationMatrix(basis.makeBasis(ax, ay, az)).premultiply(frame.setFromAxisAngle(up, heading));
  shoulder.updateWorldMatrix(true, true);
  elbow.getWorldQuaternion(q).invert().multiply(held);
  const full = 2 * atan2(q.y, q.w),
    twist = atan2(sin(full), cos(full));
  // A forearm turns about a quarter each way. Past that the wrist takes over, without a jump at half a turn.
  elbow.rotateY(0.62 * w * (abs(twist) < 1.5 ? twist : (Math.sign(twist) * 1.5 * (PI - abs(twist))) / (PI - 1.5)));
  elbow.updateWorldMatrix(false, true);
  elbow.getWorldQuaternion(q).invert().multiply(held);
  wrist.quaternion.slerp(q, w);
}
