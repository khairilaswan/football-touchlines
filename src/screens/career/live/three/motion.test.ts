import test from "node:test";
import assert from "node:assert/strict";
import { athleteGeometry, skeleton } from "./athlete";
import { footCycle, legAngles, strikePose, release, interception } from "./motion";
import { sampleMatch } from "../matchFrame";
import { shrug } from "./ik";
import * as T from "three";
import type { MatchEvent } from "../../../../types";

const pitch = { frame_len: 47, fps: 10, pitch_length: 105, pitch_width: 68, slot_players: Array.from({ length: 22 }, (_, i) => 100 + i) };
function sample(values: number[], frame: number) {
  const data = values.flatMap((x, i) => [
    x,
    342,
    i === 3 ? 4 : 0,
    ...pitch.slot_players.flatMap((_, j) => (j === 11 ? [1020, 340] : [300 + 20 * j, 342])),
  ]);
  return sampleMatch(pitch, data, [], [], frame)!;
}

test("interpolation passes through engine ticks without overshooting a stop, turn or restart", () => {
  const xs = [900, 931, 943, 943, 916, 525, 525];
  for (let i = 0; i < xs.length; i++) {
    assert.equal(sample(xs, i).bm, xs[i] / 10);
    for (let j = 1; j < 10 && i + 1 < xs.length; j++) {
      const f = sample(xs, i + j / 10);
      assert.ok(f.bz >= 0 && f.bz <= 0.4);
      assert.ok(f.bm >= Math.min(xs[i], xs[i + 1]) / 10 && f.bm <= Math.max(xs[i], xs[i + 1]) / 10);
    }
  }
  assert.equal(sample(xs, 4.99).bm, 91.6);
  const before = sample(xs, 0.999).bm,
    mid = sample(xs, 1).bm,
    after = sample(xs, 1.001).bm;
  assert.ok(Math.abs(mid - before - (after - mid)) < 0.00001);
});

test("each planted foot holds its ground as the pelvis advances", () => {
  for (const length of [1.25, 2, 3.6]) {
    const first = footCycle(0, length, 0.6);
    for (const phase of [0.015, 0.04, 0.09, 0.135]) {
      const foot = footCycle(phase, length, 0.6);
      assert.ok(Math.abs(foot.forward + length * phase - first.forward) < 1e-6);
      assert.equal(foot.lift, 0);
    }
    assert.deepEqual(first, footCycle(1, length, 0.6));
  }
});

test("ankle orientation is preserved over the stride, including full extension", () => {
  for (let frame = 0; frame <= 100; frame++) {
    const { forward, lift, pitch } = footCycle(frame / 100, 3.9, 1);
    const { hip, knee, ankle } = legAngles(forward, 0.78 - lift, pitch);
    assert.ok(knee > 0 && knee < Math.PI);
    assert.ok(Math.abs(hip + knee + ankle - pitch) < 0.000001);
  }
});

test("release selects the nearest player and blends the kick into the next step", () => {
  const xs = [375, 378, 380, 402, 426, 446, 466];
  assert.equal(release(sample(xs, 2))?.index, 4);
  assert.equal(release(sample(xs, 2.5))?.age, 0.05);
  assert.equal(strikePose(-0.32, 1).blend, 0);
  assert.ok(strikePose(-0.15, 1).reach < 0);
  assert.ok(strikePose(0.12, 1).reach > 0);
  assert.equal(strikePose(0.46, 1).blend, 0);
  assert.equal(release(sample([380, 380, 525, 525], 1)), undefined);
});

test("a goalkeeper reaches for the ball at its closest approach, before the goal", () => {
  const events: MatchEvent[] = [
    { team: 0, frame: 6, minute: 1, stoppage: 0, kind: { type: "goal", scorer: 101, assist: 100, penalty: false, own_goal: false } },
  ];
  const sampleAt = (n: number) => sample([935, 963, 983, 1002, 1021, 1042, 1060], n);
  assert.equal(interception(sampleAt(4), events, 11)?.weight, 1);
  assert.equal(interception(sampleAt(4), events, 0), undefined);
  assert.ok(interception(sampleAt(4), events, 11)!.weight > interception(sampleAt(2), events, 11)!.weight);
});

test("all vertices have normalized weights bound to valid bones and finite UVs", () => {
  const geometry = athleteGeometry(),
    rig = skeleton();
  const { position, skinIndex, skinWeight, uv } = geometry.attributes;
  for (let i = 0; i < position.count; i++) {
    assert.ok(skinIndex.getX(i) < rig.bones.length && skinIndex.getY(i) < rig.bones.length);
    assert.ok(Math.abs(skinWeight.getX(i) + skinWeight.getY(i) - 1) < 1e-6);
    assert.ok(uv.getX(i) >= 0 && uv.getX(i) <= 1 && uv.getY(i) >= 0 && uv.getY(i) <= 1);
  }
  geometry.dispose();
  rig.dispose();
});

test("the collarbone follows the arm, up and forward, and the arm still points where the pose aimed it", () => {
  const rig = skeleton();
  const [, , , , , , rightArm, rightElbow] = rig.bones;
  const clavicle = rig.bones[18];
  const at = (bone: T.Bone) => bone.getWorldPosition(new T.Vector3());
  const hand = () => at(rightElbow).sub(at(rightArm)).normalize();
  function move(pitch: number, out: number) {
    clavicle.rotation.set(0, 0, 0);
    rightArm.rotation.set(pitch, -0.12, -out, "ZXY");
    rig.bones[0].updateMatrixWorld(true);
    const aimed = hand(),
      joint = at(rightArm);
    const raised = shrug(clavicle, rightArm, -1);
    rig.bones[0].updateMatrixWorld(true);
    assert.ok(hand().distanceTo(aimed) < 1e-5);
    return { raised, up: at(rightArm).y - joint.y, ahead: at(rightArm).z - joint.z };
  }
  // By the side it hangs with the arm, by less than a centimetre.
  const side = move(0.05, 0.13);
  assert.equal(side.raised, 0);
  assert.ok(side.up < 0 && side.up > -0.012, `hangs ${side.up}`);
  // Straight out, as in an aeroplane celebration: the shoulder stays well below the collar.
  const level = move(0, 1.5);
  assert.ok(level.up > 0.008 && level.up < 0.03, `level arm lifts the joint ${level.up}`);
  const overhead = move(-0.05, 2.7);
  assert.ok(overhead.raised > 0.9, `raised ${overhead.raised}`);
  assert.ok(overhead.up > 0.035 && overhead.up < 0.075, `shoulder joint rises ${overhead.up}`);
  // Reaching out in front brings the shoulder forward, reaching back takes it back.
  assert.ok(move(-1.5, 0.15).ahead > 0.02);
  assert.ok(move(0.7, 0.15).ahead < -0.005);
  // And it gets there without a jump.
  let last = move(0, 0);
  for (let out = 0.02; out < 2.9; out += 0.02) {
    const next = move(0, out);
    assert.ok(Math.abs(next.up - last.up) < 0.002, `jumps at ${out}`);
    last = next;
  }
});

test("high dives stay extended until the recorded glove impact, then gather for landing", () => {
  const dive = { kind: "dive", slot: 11, frame: 1, direction: 64, save: "high" } as const;
  const glove = { kind: "keeper_touch", slot: 11, frame: 6, early_ms: 50, save: "claim" } as const;
  const at = (viewFrame: number) =>
    interception({ ...sample([0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10], viewFrame), tracked: true, moves: [dive, glove] }, [], 11)!;
  assert.equal(at(5.5).landing, 0);
  assert.ok(at(5.5).drop < 0);
  assert.ok(at(7).landing > 0 && at(7).landing < 1);
  assert.equal(at(9).landing, 1);
  assert.ok(at(9).drop > 0);
});
