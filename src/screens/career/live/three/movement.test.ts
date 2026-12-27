import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import * as T from "three";
import type { MatchMove, TeamSheet } from "../../../../types";
import { sampleMatch, stageMatch } from "../matchFrame";
import { createOfficialsState } from "../pitchDraw";
import { parseAthlete, type AthleteMeta } from "./athleteModel";
import { stridePlan } from "./locomotion";
import { buildPlayers } from "./players";
import { throwIn } from "./handling";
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

function withRig(check: (players: ReturnType<typeof buildPlayers>) => void) {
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
    check(players);
  } finally {
    if (original) Object.defineProperty(globalThis, "document", original);
    else Reflect.deleteProperty(globalThis, "document");
  }
}

test("the match skeleton gathers lateral steps and recovers from a sprint without knee lock", () => {
  withRig(players => {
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
  });
});

function action(moves: MatchMove[], z: number, held: boolean) {
  const slot = moves[0].slot;
  const data = new Int16Array(47 * 42).fill(-1);
  const motion = new Uint8Array(66 * 42);
  const ball_state = new Uint8Array(42);
  const restart = moves[0].kind === "throw";
  const [bx, bz, h] = moves.at(-1)!.contact!;
  for (let k = 0; k < 42; k++) {
    const t = (k - 20) / 10;
    const ball = restart ? [6, z + Math.max(0, t) * (z ? -10 : 10), Math.max(0, t * (5 - 5 * t))]
      : t <= 0 ? [bx / 100 - 14 * t, bz / 100, h / 100] : [6.25, z, 1.04];
    data.set(ball.map(v => Math.round(10 * v)), 47 * k);
    data.set([60, z * 10], 47 * k + 3 + slot * 2);
    ball_state[k] = t >= 0 && held ? 8 : restart && t < 0 ? 2 : 5;
  }
  const state = createOfficialsState(105, 68);
  return (players: ReturnType<typeof buildPlayers>, frame: number, dt: number) => {
    const f = sampleMatch(pitch, data, [], [], frame, { moves, motion, ball_state })!;
    const original = [f.bm, f.bym, f.bz];
    players.step(f, stageMatch(f, [], [], state), [], dt);
    assert.deepEqual([f.bm, f.bym, f.bz], original);
    const mesh = players.models[slot];
    mesh.updateMatrixWorld(true);
    const point = (id: number, y = 0) => new T.Vector3(0, y, 0).applyMatrix4(mesh.skeleton.bones[id].matrixWorld);
    return { f, point, ball: players.handBall?.clone(), hands: [point(8, -0.085), point(14, -0.085)] };
  };
}

test("four throw-ins stay behind the line, carry between the palms and release at the recorded subframe", () => {
  withRig(players => {
    const styles = new Set<string>();
    for (const z of [0, 68]) for (const speed of [9, 11, 14, 18]) {
      const move: MatchMove = { frame: 20, early_ms: 50, slot: 1, kind: "throw", speed, direction: z ? -37 : 37, contact: [600, z * 100, 0] };
      const at = action([move], z, false);
      const load = at(players, 17.9, -1);
      const p = throwIn(load.f, 1, 1, 1)!;
      styles.add(p.style);
      const forward = new T.Vector3(Math.sin(p.yaw), 0, Math.cos(p.yaw));
      assert.ok(load.ball!.clone().sub(load.point(2)).dot(forward) < -0.04, "ball goes behind the head");
      const release = at(players, 19.5, 0.16);
      assert.ok(release.ball!.y > release.point(2).y + 0.17);
      assert.ok(release.ball!.clone().sub(release.point(2)).dot(forward) > 0.13);
      for (const id of [5, 11]) {
        const boot = release.point(id);
        assert.ok((boot.z - z) * (z ? -1 : 1) <= 0);
        assert.ok(boot.y > 0.064 && boot.y < 0.11);
        assert.ok(boot.distanceTo(load.point(id)) < 0.008, "both boots planted through release");
      }
      for (const pose of [load, release]) for (const hand of pose.hands) {
        const distance = hand.distanceTo(pose.ball!);
        assert.ok(Math.abs(distance - 0.129) < 0.02, `grip distance ${distance}`);
      }
      assert.deepEqual(at(players, 19.5, 0).ball, release.ball);
      assert.deepEqual(at(players, 19.5, -1).ball, release.ball);
      assert.equal(at(players, 26.5, -1).ball, undefined);
    }
    assert.equal(styles.size, 4);
  });
});

test("gloves stay on a low cover, a collapsing catch and a high claim without reversing the shoulder", () => {
  withRig(players => {
    for (const save of ["smother", "claim", "catch"] as const) {
      const moves: MatchMove[] = [];
      if (save === "catch") moves.push({ frame: 17, slot: 0, kind: "dive", save: "collapse", direction: -64 });
      moves.push({ frame: 20, slot: 0, kind: "keeper_touch", surface: "glove", save,
        contact: save === "smother" ? [671, 3400, 3] : save === "claim" ? [642, 3400, 210] : [671, 3353, 41] });
      for (const hz of [30, 60, 120]) {
        const at = action(moves, 34, true);
        let previous: T.Vector3[] | undefined;
        for (let k = -hz; k <= hz; k++) {
          const { hands, point, ball } = at(players, 20 + 10 * k / hz, previous ? 1 / hz : -1);
          if (previous) for (const [i, hand] of hands.entries()) {
            const rate = hand.distanceTo(previous[i]) * hz;
            assert.ok(rate < 22, `${save} hand speed ${rate} at ${k}/${hz}`);
          }
          if (k === 0) {
            assert.ok(ball);
            if (save === "smother") assert.ok(point(0).y < 0.56 && ball.y < 0.2);
            if (save === "claim") assert.ok(ball.y > point(2).y + 0.32);
          }
          if (k > 0.32 * hz) {
            assert.ok(ball);
            for (const hand of hands) assert.ok(Math.abs(hand.distanceTo(ball) - 0.137) < 0.03);
          }
          previous = hands;
        }
      }
    }
  });
});

test("a set keeper tracks the near post and separates a one-handed deflection from a catch", () => {
  withRig(players => {
    for (const sign of [-1, 1]) {
      const at = action([{ frame: 20, slot: 0, kind: "keeper_touch", save: "tip", contact: [642, 3400 + sign * 300, 206] }], 34, false);
      const pose = at(players, 18, -1);
      const facing = new T.Vector3(0, 0, 1).applyQuaternion(players.models[0].skeleton.bones[0].quaternion);
      assert.ok(facing.z * sign > 0.42);
      assert.ok(pose.point(0).y < 0.92);
      for (const save of ["tip", "parry", "punch"] as const) {
        const high = save === "tip", standing = save === "punch";
        const moves: MatchMove[] = [];
        if (!standing) moves.push({ frame: 17, slot: 0, kind: "dive", save: high ? "high" : "extension", direction: sign * 64 });
        moves.push({ frame: 20, slot: 0, kind: "keeper_touch", surface: "glove", save,
          contact: [high || standing ? 642 : 671, 3400 + sign * (standing ? 22 : 80), high ? 206 : standing ? 184 : 67] });
        const deflect = action(moves, 34, false);
        const { hands, ball, f } = deflect(players, 20, -1);
        assert.equal(ball, undefined, "no attachment after a loose deflection");
        const centre = new T.Vector3(f.bm, f.bz + 0.119, f.bym);
        const reach = hands.map(h => h.distanceTo(centre));
        assert.ok(Math.min(...reach) < 0.23 && Math.max(...reach) > 0.33, `${save} distances ${reach}`);
        assert.equal(deflect(players, 23, 0.3).ball, undefined);
      }
    }
  });
});
