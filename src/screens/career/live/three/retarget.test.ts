import assert from "node:assert/strict";
import test from "node:test";
import * as T from "three";
import { athleteGeometry, skeleton } from "./athlete";
import { clipFor, clips, Layers, type ClipName } from "./clips";
import { identity, fitRig } from "./identity";
import { aerialReach, bootTarget, closestTouch, contactPoint, placeLeg, Plant, reachHand } from "./ik";
import { release } from "./motion";
import { sampleMatch } from "../matchFrame";
import type { MatchLook, MatchMove } from "../../../../types";

const look: MatchLook = {
  skin_tone: 3,
  hair_style: "Quiff",
  hair_colour: "Brown",
  build: "lean",
  face_seed: 1988343,
  height_cm: 184,
  weight_kg: 79,
};
function rig() {
  const mesh = new T.SkinnedMesh(athleteGeometry());
  const sk = skeleton();
  mesh.add(sk.bones[0]);
  mesh.bind(sk);
  return mesh;
}
const point = (b: T.Bone) => b.getWorldPosition(new T.Vector3());
function sample(moves: MatchMove[], flip = false) {
  const motion = new Uint8Array(66 * 10);
  const pitch = { frame_len: 47, pitch_length: 105, pitch_width: 68, slot_players: Array.from({ length: 22 }, (_, i) => i + 101), fps: 10 };
  return sampleMatch(
    pitch,
    new Int16Array(47 * 10),
    flip ? [0, 4].map((frame) => ({ frame, start_minute: 1, length_minutes: 45 })) : [],
    [],
    5,
    { moves, motion },
  )!;
}

test("independent rigs retarget the same bind mesh and clear the outgoing player's proportions", () => {
  const mesh = rig(),
    b = mesh.skeleton.bones;
  assert.equal(new Set(b.map((bone) => bone.name)).size, b.length);
  const large = identity(31, undefined, {
    ...look,
    height_cm: 202,
    weight_kg: 102,
    leg_length: 94,
    muscularity: 99,
    arm_length: 88,
    torso_length: 25,
    hair_style: "Man bun",
    hair_length: "long",
  });
  const small = identity(78, undefined, { ...look, height_cm: 169, leg_length: 21, arm_length: 18, torso_length: 91, hair_style: "Buzz" });
  assert.deepEqual(identity(5), identity(5));
  assert.notDeepEqual(identity(5), identity(6));
  for (const p of [small, large, small]) {
    fitRig(mesh, p, true);
    const crown = point(b[2]).y + 0.122 * p.scale;
    assert.ok(Math.abs(crown + p.hips * p.scale - p.a.height_cm! / 100) < 1e-6);
    assert.ok(Math.abs(point(b[5]).y + p.hips * p.scale - 0.079 * p.scale) < 1e-6);
    assert.ok(mesh.morphTargetInfluences!.every(Number.isFinite));
    assert.equal(b[22].scale.y, p === small ? 0.01 : 1);
    assert.ok(Math.abs(point(b[6]).distanceTo(point(b[8])) - 0.554 * p.scale * p.arm) < 1e-6);
  }
  for (const attr of mesh.geometry.morphAttributes.position!) {
    assert.equal(attr.count, mesh.geometry.attributes.position.count);
    assert.ok(attr.array.every(Number.isFinite));
    assert.ok(
      attr.array.some((d) => d !== 0),
      attr.name,
    );
  }
});
test("gait, posture and running style affect movement independently of height", () => {
  const long = identity(1, undefined, { ...look, gait: "long", run_style: "gliding", posture: "upright" });
  const quick = identity(1, undefined, { ...look, gait: "brisk", run_style: "choppy", posture: "hunched" });
  assert.equal(long.scale, quick.scale);
  assert.ok(long.stride > quick.stride && long.bob < quick.bob && long.posture < quick.posture);
});
test("every motion curve cycles or eases to neutral, with mirrored twist but equal compression", () => {
  const l = new Layers();
  const keys = Object.keys(clips) as ClipName[];
  assert.ok(keys.length >= 50);
  assert.equal(new Set(keys.map((k) => JSON.stringify(clips[k].keys))).size, keys.length);
  for (const k of keys) {
    const c = clips[k];
    const pose = (t: number, mirror = 1) => {
      l.reset();
      l.add(k, t, 1, mirror);
      return Array.from(l.values);
    };
    assert.deepEqual(pose(-c.before), pose(c.after));
    assert.ok(c.keys.flat().every(Number.isFinite));
    const mid = pose(c.loop ? 0.25 : 0);
    assert.ok(
      mid.some((v) => v !== 0),
      k,
    );
    const reflected = pose(c.loop ? 0.25 : 0, -1);
    assert.equal(mid[3], reflected[3]);
    assert.ok(mid[1] === -reflected[1]);
    if (!c.loop) assert.ok(pose(c.after).every((v) => v === 0));
  }
});
test("plant stays in world space and releases on a cut, toe-off or pivot", () => {
  const plant = new Plant();
  const a = new T.Vector3(9, 0.1, 8);
  const step = a.clone();
  plant.apply(step, 0.04, 0, true, true, 0);
  step.x += 0.12;
  step.z -= 0.13;
  plant.apply(step, 0.09, 0.13, true, false, 1 / 60);
  assert.ok(step.equals(a));
  step.x += 0.16;
  plant.apply(step, 0.11, 1.45, true, false, 0.02);
  assert.equal(step.x, 9.16);
  step.z = 8.12;
  plant.apply(step, 0.29, 1.45, false, false, 0.1);
  assert.equal(step.z, 8.12);
  step.z = 36;
  plant.apply(step, 0.21, 1, true, true, 0);
  assert.equal(step.z, 36);
});
test("two-bone leg meets reachable lateral targets and does not extend past the boot", () => {
  const mesh = rig(),
    b = mesh.skeleton.bones;
  for (const length of [15, 50, 94]) {
    const p = identity(9, undefined, { ...look, leg_length: length });
    fitRig(mesh, p, false);
    for (const side of [-1, 1]) {
      const j = side === 1 ? 9 : 3;
      const target = new T.Vector3(side * 0.16, -0.69, 0.17);
      placeLeg(b[j], b[j + 1], b[j + 2], target, 0.02, 0.1);
      assert.ok(point(b[j + 2]).distanceTo(target.multiplyScalar(p.scale)) < 0.00001);
      placeLeg(b[j], b[j + 1], b[j + 2], new T.Vector3(2, -2, 0), 0, 0);
      assert.ok(point(b[j]).distanceTo(point(b[j + 2])) <= 0.87 * p.leg * p.scale);
    }
  }
});
test("goalkeeper reaches the ball surface through a rotated parent and limits unreachable saves", () => {
  const mesh = rig(),
    b = mesh.skeleton.bones;
  b[0].rotation.set(0.06, 1.7, 0.8);
  b[16].rotation.set(0.13, 0.1, 0.07);
  const target = point(b[6]).add(new T.Vector3(0.36, 0.32, 0.22));
  reachHand(b[6], b[7], b[8], target, -1, 1);
  assert.ok(Math.abs(point(b[8]).distanceTo(target) - 0.17) < 1e-6);
  reachHand(b[6], b[7], b[8], new T.Vector3(3, 4, 5), -1, 1);
  assert.ok(point(b[6]).distanceTo(point(b[8])) < 0.554);
});
test("aerial pose reaches the ball without modifying the pitch position or contact target", () => {
  const b = rig().skeleton.bones;
  const target = point(b[2]).add(new T.Vector3(0.9, 0.3, 0.2)),
    before = target.clone();
  aerialReach(b[0], b[2], b[12], b[6], target, 0, "header");
  assert.ok(Math.abs(point(b[2]).distanceTo(target) - 0.218) < 1e-6);
  assert.ok(target.equals(before));
});
test("same-tick touch, catch and parry use the appropriate hands and the pre-control position in both halves", () => {
  const save: MatchMove = { slot: 0, frame: 5, kind: "keeper_touch", contact: [311, 4221, 101] };
  const caught = sample([save, { ...save, kind: "control" }]);
  const loose = sample([save, { ...save, kind: "touch" }], true);
  assert.equal(closestTouch(caught, 0), save);
  assert.equal(closestTouch(loose, 0), save);
  assert.equal(clipFor(caught, save, 0), "catch");
  assert.equal(clipFor(loose, save, 0), "parry");
  assert.equal(clipFor(caught, caught.moves[1], 0), undefined);
  const a = contactPoint(caught, save, new T.Vector3()),
    b = contactPoint(loose, save, new T.Vector3());
  assert.ok(a.distanceTo(new T.Vector3(3.11, 1.129, 42.21)) < 1e-6);
  assert.equal(a.x + b.x, 105);
  assert.equal(a.z + b.z, 68);
});
test("nearby kicks keep their own side and follow-through", () => {
  const f = sample([
    { frame: 4, slot: 2, kind: "pass", left: false },
    { frame: 5, slot: 1, kind: "shot", left: true },
  ]);
  assert.equal(release(f, 2)?.left, false);
  assert.equal(release(f, 1)?.left, true);
  assert.equal(release(f, 3), undefined);
});

test("inside passes and shots present the correct surface to a grounded ball", () => {
  const b = rig().skeleton.bones;
  b[0].position.set(20, 0.95, 15);
  b[0].updateMatrixWorld(true);
  const impact = new T.Vector3(20, 0.119, 15.47);
  for (const drive of [true, false]) {
    for (const side of [-1, 1]) {
      const j = side === 1 ? 9 : 3;
      const target = new T.Vector3();
      bootTarget(b[0], b[j], impact, 0, side, 1, drive, target);
      placeLeg(b[j], b[j + 1], b[j + 2], b[0].worldToLocal(target.clone()), 0.11, 0);
      const boot = point(b[j + 2]);
      assert.ok(boot.distanceTo(target) < 0.001);
      if (drive) assert.ok(Math.abs(impact.z - boot.z - 0.31) < 0.001);
      else assert.ok(Math.abs((boot.x - impact.x) * side - 0.165) < 0.001);
    }
  }
});
