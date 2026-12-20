import assert from "node:assert/strict";
import test from "node:test";
import * as T from "three";
import type { MatchMove } from "../../../../types";
import {
  armCycle,
  jogStyles,
  landingDrop,
  movementStyle,
  restingPose,
  runs,
  soleHeight,
  stepPose,
  strideShape,
  supportLength,
  swingFreedom,
  walks,
} from "./gait";
import { controlTravel, strikePose, strikeTravel, techniqueFor, techniques } from "./kicks";
import { Plant } from "./ik";
import { legAngles, contactReach } from "./motion";
import { identity, fitRig } from "./identity";
import { athleteGeometry, skeleton } from "./athlete";
import { followPath } from "./procession";

test("the player's walk and run independently change the actual ankle and arm paths", () => {
  for (const run of [0, 1]) {
    const variants = Object.keys(run ? runs : walks);
    const paths = variants.map((key) => {
      const style = movementStyle(123, run ? { run_style: key } : { gait: key });
      const shape = strideShape(style, run);
      const foot = stepPose(0.72, run ? 3.4 : 1.48, shape);
      const arm = armCycle(0.27, shape, -1, 0);
      return [foot.lift, arm.pitch];
    });
    assert.equal(variants.length, 5);
    for (const axis of [0, 1]) assert.equal(new Set(paths.map((p) => p[axis])).size, 5);
  }
  assert.deepEqual(movementStyle(789), movementStyle(789));
  const oldSave = Array.from({ length: 22 }, (_, i) => identity(107 + i).movement);
  assert.ok(new Set(oldSave.map((p) => p.run)).size >= 4);
  assert.ok(new Set(oldSave.map((p) => p.walk)).size >= 4);
});

test("ground sweeps cancel forward motion and preserve ankle velocity through heel strike and toe-off", () => {
  const eps = 1e-6;
  for (const gait of Object.keys(walks))
    for (const run_style of Object.keys(runs)) {
      for (const [length, run] of [
        [0.68, 0],
        [1.6, 0],
        [2.3, 0.5],
        [3.8, 1],
      ]) {
        const shape = strideShape(movementStyle(17, { gait, run_style }), run);
        const foot = (p: number) => stepPose(p, length, shape);
        const support = supportLength(length, run);
        for (const p of [0, support]) {
          for (const key of ["forward", "lift", "pitch"] as const) {
            const v = (foot(p + eps)[key] - foot(p - eps)[key]) / (2 * eps);
            assert.ok(Math.abs(v - (key === "forward" ? -length : 0)) < 0.002, key);
          }
        }
        for (let i = 0; i < 100; i++) {
          const p = i / 100,
            f = foot(p);
          assert.ok(f.lift >= 0 && f.lift < 0.45 && Math.abs(f.forward) < 0.6);
          if (f.stance) assert.ok(Math.abs(f.forward + p * length - foot(0).forward) < 1e-6);
        }
      }
    }
});

test("a sharp cut unweights the planted boot instead of teleporting to the new target", () => {
  for (const fps of [30, 60, 120]) {
    const plant = new Plant(),
      pos = new T.Vector3(0, 0.1, 0),
      prev = pos.clone();
    plant.apply(pos, 0, 0, true, true, 0);
    let raised = false;
    for (let i = 1; i <= fps * 0.42; i++) {
      pos.set((i / fps) * 1.5, 0.1, 0);
      plant.apply(pos, i / fps, (1.84 * i) / fps, true, false, 1 / fps);
      assert.ok(pos.distanceTo(prev) * fps < 7);
      if (pos.y > 0.125) raised = true;
      prev.copy(pos);
    }
    assert.ok(raised);
  }
});

test("passing follows the recorded surface and generates repeatable, distinct follow-throughs", () => {
  const pass: MatchMove = { kind: "pass", left: false, slot: 4, frame: 9, speed: 13, contact: [5000, 3200, 0], surface: "inside" };
  assert.equal(techniqueFor({ ...pass, speed: 6 }, 3), "redirect");
  assert.equal(techniqueFor({ ...pass, surface: "outside" }, 3), "outside");
  assert.equal(techniqueFor({ ...pass, surface: "heel" }, 3), "heel");
  assert.equal(techniqueFor({ ...pass, surface: "instep" }, 3), "drive");
  const variants = new Set(Array.from({ length: 22 }, (_, i) => techniqueFor(pass, i)));
  assert.deepEqual(variants, new Set(["sweep", "sidefoot"]));
  assert.equal(techniqueFor(pass, 14), techniqueFor({ ...pass, left: true }, 14));
  const poses = new Set<string>();
  for (const key of Object.keys(techniques) as (keyof typeof techniques)[]) {
    const pose = (age: number) => strikePose(age, 0.6, key);
    assert.equal(pose(-0.32).blend, 0);
    assert.equal(pose(0).blend, 1);
    assert.equal(pose(0.46).blend, 0);
    assert.ok(Math.abs(pose(0.01).reach - pose(-0.01).reach) > 0.01);
    const { reach, lift, turn } = pose(0.09);
    poses.add(JSON.stringify([reach, lift, turn]));
  }
  assert.equal(poses.size, Object.keys(techniques).length);
  assert.ok(strikePose(0.1, 0.5, "heel").reach < 0);
});

test("walkout poses are deterministic on a seek and both legs remain connected across the stride", () => {
  const mesh = new T.SkinnedMesh(athleteGeometry(3), new T.MeshBasicMaterial());
  const rig = skeleton(),
    b = rig.bones;
  mesh.add(b[0]);
  mesh.bind(rig);
  mesh.boundingSphere = new T.Sphere();
  const p = identity(124);
  fitRig(mesh, p, false);
  function sample(d: number) {
    followPath(mesh, p, 51, 68 - d, Math.PI, d, 1.52, false);
    mesh.updateMatrixWorld(true);
    for (const i of [3, 9]) {
      const ankle = b[i + 2].getWorldPosition(new T.Vector3());
      assert.ok(ankle.y > 0.07 && ankle.y < 0.34);
      assert.ok(ankle.distanceTo(b[i].getWorldPosition(new T.Vector3())) <= 0.871 * p.leg * p.scale);
    }
    return b.map((bone) => bone.matrixWorld.toArray());
  }
  const first = sample(0.3);
  for (let i = 0; i < 240; i++) sample((i / 60) * 1.52);
  assert.deepEqual(sample(0.3), first);
  rig.dispose();
  mesh.geometry.dispose();
  mesh.material.dispose();
});

test("knee extension slows progressively without changing a reachable contact", () => {
  const bend = (d: number) => legAngles(0, d, 0).knee;
  assert.ok(Math.abs(0.87 * Math.cos(bend(contactReach) / 2) - contactReach) < 1e-7);
  const step = 0.001;
  let previous = bend(contactReach);
  for (let n = 1; n <= 70; n++) {
    const current = bend(contactReach + n * step);
    assert.ok(current < previous && previous - current < 0.014 && current > 0);
    previous = current;
  }
  assert.ok(bend(0.92) - bend(0.921) < 0.002);
});

test("jogs have individual recoveries and join the walk and sprint without a pose jump", () => {
  const lift = new Set<number>();
  for (const run_style of Object.keys(runs)) {
    const style = movementStyle(180, { run_style });
    const at = (r: number) => strideShape(style, r);
    assert.ok(jogStyles[run_style as keyof typeof jogStyles].includes(style.jog));
    assert.equal(at(0.5).heel, style.jog.heel);
    lift.add(stepPose(0.71, 2.25, at(0.5)).lift);
    for (const key of ["heel", "toe", "arm", "elbow", "recovery"] as const) {
      assert.ok(Math.abs(at(0.50001)[key] - at(0.49999)[key]) < 1e-7);
    }
    for (const leg of [0.895, 1, 1.105]) {
      for (let frame = 1; frame <= 120; frame++) {
        const height = (i: number) => landingDrop(leg, 3.7, 1, (i * Math.PI * 4) / 120);
        assert.ok(Math.abs(height(frame) - height(frame - 1)) < 0.003);
      }
    }
  }
  assert.equal(lift.size, 5);
});

test("both soles are grounded at rest, with weight transfer that settles for a keeper", () => {
  assert.equal(soleHeight(0), 0.079);
  const style = movementStyle(134);
  const a = restingPose(0, style, 1, 0),
    b = restingPose(2, style, 1, 0);
  assert.notEqual(a.shift, b.shift);
  assert.equal(a.stagger, b.stagger);
  assert.equal(restingPose(2, style, -1, 0).stagger, -a.stagger);
  assert.equal(Math.abs(restingPose(2, style, 1, 1).shift), 0);
  assert.deepEqual(a, restingPose(0, style, 1, 0));
});

test("toe-off immediately follows the swing when the plant needed no correction", () => {
  for (const fps of [30, 60, 120]) {
    const p = new Plant(),
      at = new T.Vector3(2, 0.079, 4);
    p.apply(at, 0, 0, true, true, 0);
    at.z += 4 / fps;
    p.apply(at, 0.3, 0, false, false, 1 / fps);
    assert.equal(at.z, 4 + 4 / fps);
  }
});

test("the boot keeps moving through impact on either foot, including heel passes and sole rolls", () => {
  for (const style of Object.keys(techniques) as (keyof typeof techniques)[]) {
    const at = (age: number) => strikeTravel(age, 0.7, style);
    assert.equal(Math.abs(at(0)), 0);
    for (const hz of [30, 60, 120]) {
      const rate = (at(1 / hz) - at(-1 / hz)) * hz * 0.5;
      assert.ok(style === "heel" ? rate < -1 : rate > 1);
    }
  }
  for (const k of ["close", "sprint", "roll", "drag", "cushion", "shield", "feint", "across", "heavy"] as const) {
    const a = controlTravel(k, 0.04, 1),
      b = controlTravel(k, 0.04, -1);
    const centre = controlTravel(k, 0, 1);
    assert.equal(Math.hypot(centre.across, centre.forward), 0);
    assert.equal(a.forward, b.forward);
    assert.ok(a.across === -b.across);
    if (k === "cushion" || k === "drag") assert.ok(a.forward < 0);
    if (k === "roll") assert.ok(Math.abs(a.across) > Math.abs(a.forward));
  }
});

test("a carrying stride holds the turf and rolls into the swing at both walking and running pace", () => {
  for (const [length, run] of [
    [0.74, 0],
    [1.6, 0.2],
    [2.45, 0.6],
    [3.55, 1],
  ]) {
    const support = supportLength(length, run);
    const shape = strideShape(movementStyle(93), run, 0, 0, 1);
    const ground = (phase: number) => stepPose(phase, length, shape, 1).forward + phase * length;
    for (let step = 1; step <= 30; step++) {
      assert.ok(Math.abs(ground((support * step) / 30) - ground(0)) < 1e-6);
    }
    const dt = 1e-6;
    for (const boundary of [support, 1]) {
      assert.ok(Math.abs(ground(boundary + dt) - ground(boundary - dt)) / (2 * dt) < 0.002);
    }
    assert.ok(Math.abs(ground(1) - ground(0) - length) < 1e-6);
  }
});

test("a partial touch keeps a planted anchor and full contact clears residual correction", () => {
  const plant = new Plant();
  const boot = new T.Vector3(3, 0.08, 7);
  plant.apply(boot, 0, 0, true, true, 0);
  boot.z += 0.1;
  plant.apply(boot, 0.02, 0, true, false, 1 / 60, 0.12);
  assert.equal(boot.z, 7);
  boot.z = 7.18;
  plant.apply(boot, 0.04, 0, false, false, 1 / 60, 1);
  assert.equal(boot.z, 7.18);
});

test("a sprint touch cannot tow the supporting leg and there is time to plant between touches", () => {
  for (const pace of [4.5, 6, 7.5]) {
    const length = pace / 2.2;
    const shape = strideShape(movementStyle(52), 1, 0, 0, 1);
    let planted = 0;
    for (let i = 0; i < 240; i++) {
      const phase = i / 240;
      const leg = stepPose(phase, length, shape, 1);
      const weight = swingFreedom(leg.swing, 1);
      if (leg.stance) {
        planted++;
        assert.equal(weight, 0);
        assert.ok(Math.abs(phase * length + leg.forward - stepPose(0, length, shape, 1).forward) < 1e-5);
      }
      if (phase === 0.75) assert.equal(weight, 1);
    }
    assert.ok(planted / 240 / 2.2 > 0.1);
  }
});
