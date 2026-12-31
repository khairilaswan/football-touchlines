import * as T from "three";

const { clamp, smoothstep } = T.MathUtils;

// Local rotation of a limb's downward axis. Spinning a wrist or rotating
// the whole team for a replay should not pull on a shirt sleeve.
function forward(q: T.Quaternion) {
  return -2 * (q.y * q.z + q.w * q.x);
}

function lift(q: T.Quaternion) {
  return 2 * (q.x * q.x + q.z * q.z);
}

// Three damped modes on each half of the kit. Positions are measured in
// fractions of the allowed travel. The mesh supplies the pinning weights
// and travel in metres. Interpolate the driver between incoming poses.
function panel() {
  const pose = new T.Vector4(0, 0, 0, 0);
  const lag = new T.Vector4(0, 0, 0, 0);
  const position = new T.Vector3();
  const velocity = new T.Vector3();
  const previous = new T.Vector3();
  const target = new T.Vector3();
  return {
    pose, lag,
    sample(bones: T.Bone[], thigh: number, dt: number, amount: number, turn: number, bounce: number) {
      const arm = bones[thigh + 3].quaternion;
      const elbow = bones[thigh + 4].quaternion;
      const knee = bones[thigh + 1].quaternion;
      pose.set(forward(arm), Math.min(1, lift(arm) * .68 + lift(elbow) * .13),
        forward(bones[thigh].quaternion), Math.min(1, lift(knee) * .76));
      if (!amount) {
        lag.set(0, 0, 0, 0);
        return;
      }
      // Shoulder pull, sleeve swing, trouser leg. The waist also reacts
      // to the vertical travel of the pelvis on foot plant and landing.
      target.set(.53 * pose.x + .39 * pose.y + .38 * turn - .28 * pose.z - bounce,
        pose.x + .17 * forward(elbow), pose.z - .28 * pose.w - .45 * bounce);
      if (dt < 0) {
        position.copy(target);
        velocity.setScalar(0);
      } else if (dt > 0) {
        const steps = Math.ceil(dt * 120), h = dt / steps;
        for (let i = 1; i <= steps; i++) {
          for (let j = 0; j < 3; j++) {
            const rate = j === 0 ? 24 : j === 1 ? 34 : 29;
            const from = previous.getComponent(j);
            const to = from + (target.getComponent(j) - from) * (i / steps);
            const x = position.getComponent(j), v = velocity.getComponent(j);
            const next = v + h * rate * (rate * (to - x) - 1.38 * v);
            position.setComponent(j, x + next * h);
            velocity.setComponent(j, next);
          }
        }
      }
      if (dt !== 0) previous.copy(target);
      lag.set(position.x - previous.x, position.y - previous.y, position.z - previous.z, 0)
        .clampScalar(-1, 1).multiplyScalar(amount);
    },
  };
}

/** One solver per skinned kit, sampled after animation and IK, before any
 * shadow/colour passes. Neither the frame count nor wall time advances it. */
export function kitMotion(detail: number) {
  const right = panel(), left = panel();
  const torso = new T.Vector4(0, 0, 0, 0);
  const lastRoot = new T.Vector3();
  let last = NaN, active = false, walkout = false;
  return {
    uniforms: {
      rightPull: { value: right.pose }, leftPull: { value: left.pose },
      rightLag: { value: right.lag }, leftLag: { value: left.lag }, torsoPull: { value: torso },
    },
    reset() {
      last = NaN;
    },
    sample(bones: T.Bone[], pixels: number, time: number, intro?: number) {
      const start = detail === 1 ? 210 : 112;
      const amount = detail > 0 ? smoothstep(pixels, start, start + 112) : 0;
      const now = intro ?? time;
      const root = bones[0].position;
      const elapsed = now - last;
      const continuous = active && amount > 0 && walkout === (intro !== undefined) &&
        elapsed >= 0 && elapsed <= .2 && root.distanceToSquared(lastRoot) <= (elapsed * 14 + .25) ** 2;
      const dt = continuous ? elapsed : -1;
      const bounce = dt > 0 ? clamp((root.y - lastRoot.y) * .24 / dt, -.48, .48) : 0;
      const spine = bones[1].rotation, chest = bones[16].rotation;
      const twist = clamp(spine.y + chest.y, -1, 1);
      torso.set(twist, clamp(spine.x + chest.x, -.9, 1), clamp(spine.z + chest.z, -1, 1), amount);
      right.sample(bones, 3, dt, amount, -twist, bounce);
      left.sample(bones, 9, dt, amount, twist, bounce);
      lastRoot.copy(root);
      last = now;
      walkout = intro !== undefined;
      active = amount > 0;
    },
  };
}
