import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import * as T from "three";
import { ARM, LEG, parseMotion, Pose } from "./capture";
import { gaits } from "./gaitBlend";
import { Mover, type Stride } from "./mover";

const bin = readFileSync(new URL("./maps/motion/motion.bin", import.meta.url));
const motion = parseMotion(bin.buffer.slice(bin.byteOffset, bin.byteOffset + bin.byteLength));

function stride(vx: number, vz: number, phase: number, dt: number, reset: boolean): Stride {
  return {
    vx, vz, phase, dt, reset, speed: Math.hypot(vx, vz), yaw: 0, length: 1, x: 0, z: 0, ax: 0, az: 0,
    pivot: 0, ready: 0, watch: 0, gaze: 0, nod: 0, tired: 0, acts: [], time: 0,
  };
}

function angle(a: Pose, b: Pose, j: number) {
  return new T.Quaternion().fromArray(a.turns, j * 4).angleTo(new T.Quaternion().fromArray(b.turns, j * 4));
}

test("both feet land on the shared beat at every pace, including mirrored side steps", () => {
  const pose = new Pose();
  for (let seed = 0; seed < 20; seed++) {
    const { forward, back, side } = gaits(motion, seed);
    for (const gait of [forward, back, side]) {
      for (const speed of [0.8, 1.25, 1.5, 2, 2.55, 3.2, 3.5, 4.3, 6.7, 8]) {
        gait.advance(speed, 0, true);
        for (const mirror of [false, true]) {
          for (const foot of [0, 1]) {
            const length = gait.read(foot / 2, pose, mirror);
            assert.ok(Math.abs(length - gait.length(speed)) < 0.002);
            assert.ok(pose.feet[foot] > 0.99, `seed ${seed}, speed ${speed}, foot ${foot}`);
            gait.read(foot / 2 - 0.04, pose, mirror);
            assert.ok(pose.feet[foot] < 0.05);
          }
        }
      }
    }
  }
});

test("changing shuffle direction transfers weight without swapping legs in one frame", () => {
  for (const keeper of [true, false]) {
    for (const fps of [30, 60, 120]) {
      for (let k = 0; k < 32; k++) {
        const mover = new Mover(motion, 1, 1, k, keeper);
        const phase = k / 32;
        mover.stride(stride(2.3, 0, phase, 1 / fps, true));
        const before = new Pose().copy(mover.pose);
        // Hold the stride clock fixed to isolate just the change of direction.
        mover.stride(stride(-2.3, 0, phase, 1 / fps, false));
        for (const j of [...ARM.left, ...ARM.right, ...LEG.left, ...LEG.right]) {
          const delta = angle(before, mover.pose, j);
          assert.ok(delta < 9 / fps, `${fps} fps, phase ${phase}, joint ${j} turned ${delta}`);
        }
      }
    }
  }
});

test("a check from a run lets the arms settle and a seek forgets the old stance", () => {
  for (const fps of [30, 60, 120]) {
    const mover = new Mover(motion, 1, 1, 957546, false);
    const last = new Pose();
    let phase = 0;
    for (let frame = 0; frame <= fps; frame++) {
      const t = frame / fps;
      const speed = 4 * (1 - Math.min(1, t / 0.65));
      const length = mover.strideLength(speed);
      phase += speed / (length * fps);
      mover.stride({ ...stride(0, speed, phase, 1 / fps, frame === 0), length, time: t });
      if (frame) {
        for (const j of [...ARM.left, ...ARM.right]) {
          const delta = angle(last, mover.pose, j);
          assert.ok(delta < 15 / fps, `${fps} fps, frame ${frame}, joint ${j} turned ${delta}`);
        }
      }
      last.copy(mover.pose);
    }
    const seek = stride(-1.7, -0.6, 0.74, 0, true);
    const fresh = new Mover(motion, 1, 1, 957546, false);
    mover.stride(seek);
    fresh.stride(seek);
    assert.deepEqual(mover.pose, fresh.pose);
    assert.deepEqual(mover.root, fresh.root);
    for (const side of [-1, 1]) assert.deepEqual(mover.boot(side).want, fresh.boot(side).want);
  }
});

test("same-parity players have distinct, repeatable strides", () => {
  const sample = (seed: number) => {
    const { forward } = gaits(motion, seed);
    const pose = new Pose();
    return [1, 1.5, 2.45, 3.1, 3.6].map(speed => {
      forward.advance(speed, 0, true);
      forward.read(0.22, pose);
      return pose.turns[ARM.left[1] * 4];
    }).join(",");
  };
  const samples = new Set<string>();
  for (let i = 0; i < 22; i++) {
    const value = sample(i * 2);
    assert.equal(value, sample(i * 2));
    samples.add(value);
  }
  assert.ok(samples.size >= 18);
});

test("leading the kick with the shoulders leaves support, pelvis and full contact intact", () => {
  const base = new Pose().read(motion.jog, 0.32);
  const kick = new Pose().read(motion.shot, motion.shot.marks.hit);
  const equal = new Pose().copy(base).mix(kick, 0.4);
  const lead = new Pose().copy(base).mix(kick, 0.4, 0.6);
  assert.deepEqual(lead.hips, equal.hips);
  assert.deepEqual(lead.feet, equal.feet);
  assert.deepEqual(lead.turns.slice(LEG.right[0] * 4), equal.turns.slice(LEG.right[0] * 4));
  assert.ok(angle(lead, kick, ARM.left[1]) < angle(equal, kick, ARM.left[1]));
  assert.deepEqual(lead.mix(kick, 1, 1), kick);
});
