import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import * as T from "three";
import type { TeamSheet } from "../../../../types";
import { sampleMatch, stageMatch } from "../matchFrame";
import { createOfficialsState } from "../pitchDraw";
import { parseAthlete, type AthleteMeta } from "./athleteModel";
import { stridePlan } from "./locomotion";
import { buildPlayers } from "./players";
import { Plant } from "./ik";
import { armCycle, movementStyle, stepPose, strideDynamics, strideShape, supportLength } from "./gait";

const pitch = { frame_len: 47, fps: 10, pitch_length: 105, pitch_width: 68, slot_players: Array.from({ length: 22 }, (_, i) => 101 + i) };

// The same player either runs downfield or shuffles while facing an attacker.
function drill(sideways: boolean) {
  const n = 42;
  const data = new Int16Array(47 * n).fill(-1);
  const fine = new Int16Array(141 * n).fill(-1);
  const motion = new Uint8Array(66 * n);
  const ball_state = new Uint8Array(n).fill(sideways ? 5 : 1);
  for (let k = 0; k < n * 3; k++) {
    const seconds = (k - 2) / 30;
    const x = 20 + (sideways ? 0 : 7.6 * seconds);
    const z = 24 + (sideways ? 2.55 * seconds : 0);
    const row = [sideways ? x + 3.2 : 70, z, 0, 0, 0, x, z];
    fine.set(row.map((v) => Math.round(100 * v)), k * 47);
    fine.fill(-1, k * 47 + 3, k * 47 + 5);
    if (k % 3 === 2) {
      const tick = (k - 2) / 3;
      data.set(row.map((v) => Math.round(10 * v)), tick * 47);
      data.fill(-1, tick * 47 + 3, tick * 47 + 5);
      motion.set(sideways ? [0, 0, 26] : [0, 76, 0], tick * 66 + 3);
    }
  }
  return { data, fine, motion, at: (frame: number) => sampleMatch(pitch, data, [], [], frame, { motion, fine, ball_state })! };
}

test("fine steps join at a common velocity, preserve sample positions and cut on either axis", () => {
  const d = drill(false);
  const x = (sub: number) => d.at((sub - 2) / 3).coords[1]!.xm;
  const eps = 0.0001;
  for (let i = 3; i < 40; i++) {
    assert.ok(Math.abs(x(i) - d.fine[i * 47 + 5] / 100) < 1e-9);
    assert.ok(Math.abs((x(i + eps) + x(i - eps) - 2 * x(i)) / eps) < 0.0001);
    const plan = stridePlan(d.at(i / 3), 1, -1)!;
    assert.ok(plan.start < 1e-8 && plan.brake < 1e-8);
  }
  d.fine[8 * 47 + 6] += 300;
  assert.equal(x(7.5), x(7));
  d.data[4 * 47 + 6] += 100;
  assert.equal(d.at(3).motionAt(1, 4.5), undefined);
});

test("the moving heel rotates about the toe and repeated strides retain the same plant", () => {
  const style = movementStyle(18);
  const shape = strideShape(style, 1);
  const length = 3.8;
  const support = supportLength(length, 1);
  const paths = new Set<string>();
  for (const time of [0, 0.5, 1, 1.5]) {
    const a = strideDynamics(style, time, 0, 0, 0, 0);
    assert.deepEqual(a, strideDynamics(style, time, 0, 0, 0, 0));
    for (const phase of [0.65, 0.75, 0.85, 0.95]) {
      const u = phase * support;
      const p = stepPose(u, length, shape, 0, 1, a);
      const toe = p.forward + p.roll + u * length + 0.153 * Math.cos(p.pitch) - 0.079 * Math.sin(p.pitch);
      assert.ok(Math.abs(toe - (0.153 + support * length / 2)) < 1e-6);
    }
    paths.add(JSON.stringify([stepPose(0.48, length, shape, 0, 1, a).lift, armCycle(0.49, shape, -1, 0, a).pitch]));
  }
  assert.equal(paths.size, 4);
});

test("a completed pivot replants without waiting for another walking cycle", () => {
  const plant = new Plant();
  const ankle = new T.Vector3();
  plant.apply(ankle, 0, 0, true, true, 0);
  for (let k = 1; k <= 20; k++) plant.apply(ankle.set(0.23, 0, 0), 0.1, 0, true, false, 1 / 60);
  plant.apply(ankle.set(0.26, 0, 0), 0.1, 0, true, false, 1 / 60);
  assert.equal(ankle.x, 0.23);
});

test("the match skeleton gathers lateral steps and recovers from a sprint without knee lock", () => {
  const dir = new URL("./maps/athlete/", import.meta.url);
  const meta: AthleteMeta = JSON.parse(readFileSync(new URL("athlete.json", dir), "utf8"));
  const file = readFileSync(new URL("athlete.bin", dir));
  const art = {
    meta,
    ...parseAthlete(meta, file.buffer.slice(file.byteOffset, file.byteOffset + file.byteLength)),
    features: new T.Texture(),
    kit: new T.Texture(),
    skins: meta.skins.map(() => new T.Texture()),
  };
  const team = (kit_primary: string) => ({ starters: [], bench: [], kit_primary, kit_secondary: "#ffffff" }) as unknown as TeamSheet;
  const original = Object.getOwnPropertyDescriptor(globalThis, "document");
  // Only the blank shirt decal needs a canvas in this headless test.
  Object.assign(globalThis, { document: { createElement: () => ({ getContext: () => ({ clearRect() {} }) }) } });
  try {
    const players = buildPlayers(new T.Scene(), team("#001199"), team("#bb0000"), {} as HTMLImageElement, undefined, undefined, false, art);
    const mesh = players.models[1];
    const bones = mesh.skeleton.bones;
    const point = (id: number) => new T.Vector3().setFromMatrixPosition(bones[id].matrixWorld);
    for (const sideways of [true, false]) {
      const d = drill(sideways);
      for (const hz of [30, 60, 120]) {
        const state = createOfficialsState(105, 68);
        let last = 0, fastest = 0, widest = 0, straightest = Math.PI, highest = 0, opposite = 0;
        for (let k = 0; k < hz * 4; k++) {
          const f = d.at((k * pitch.fps) / hz);
          players.step(f, stageMatch(f, [], [], state), [], k ? 1 / hz : -1);
          mesh.updateMatrixWorld(true);
          const knee = bones[10].rotation.x;
          if (k >= hz / 2) {
            const delta = point(11).sub(point(5));
            widest = Math.max(widest, Math.hypot(delta.x, delta.z));
            fastest = Math.max(fastest, Math.abs(knee - last) * hz);
            straightest = Math.min(straightest, knee);
            const drive = point(10).x - point(0).x;
            if (drive > highest) {
              highest = drive;
              opposite = point(8).x - point(14).x;
            }
          }
          last = knee;
        }
        if (sideways) {
          assert.ok(widest > 0.55 && widest < 1, `shuffle width ${widest} at ${hz} Hz`);
          assert.ok(fastest < 10, `shuffle knee rate ${fastest} at ${hz} Hz`);
        } else {
          assert.ok(straightest > 0.15 && fastest < 30, `sprint knee ${straightest}, rate ${fastest} at ${hz} Hz`);
          assert.ok(highest > 0.32 && opposite > 0.25, "the opposite arm leads at peak knee drive");
        }
      }
    }
  } finally {
    if (original) Object.defineProperty(globalThis, "document", original);
    else Reflect.deleteProperty(globalThis, "document");
  }
});
