import { expect, test } from "bun:test";
import { readFileSync } from "node:fs";
import * as T from "three";
import { skeleton } from "../../screens/career/live/three/athlete";
import { parseAthlete, type AthleteMeta } from "../../screens/career/live/three/athleteModel";
import { fitRig, identity } from "../../screens/career/live/three/identity";
import { gear, held, moves, saddle, type Body } from "./moves";
import type { Move, Station } from "./plan";

const dir = new URL("../../screens/career/live/three/maps/athlete/", import.meta.url),
  meta = JSON.parse(readFileSync(new URL("athlete.json", dir), "utf8")) as AthleteMeta,
  file = readFileSync(new URL("athlete.bin", dir)),
  shape = parseAthlete(meta, file.buffer.slice(file.byteOffset, file.byteOffset + file.byteLength)).geometry(3, -1);

/** Short with short legs, usual, and tall with long legs. */
const sizes = [
  [165, 30, 70],
  [182, 50, 50],
  [199, 80, 25],
].map(([height_cm, leg_length, torso_length]) => ({ height_cm, leg_length, torso_length }));

function somebody(look: (typeof sizes)[number]): Body {
  const profile = identity(7, undefined, look as never, meta),
    rig = skeleton(meta.config, meta.arms),
    mesh = new T.SkinnedMesh(shape, new T.MeshBasicMaterial());
  mesh.add(rig.bones[0]);
  mesh.bind(rig);
  fitRig(mesh, profile, false, true);
  return { bones: rig.bones, profile, grip: new T.Vector2() };
}
const s = (move: Move): Station => ({ move, x: 1.3, z: -2.1, yaw: 0.7 });
const palm = (b: Body, side: number) => new T.Vector3(0, -0.085, 0).applyMatrix4(b.bones[side > 0 ? 14 : 8].matrixWorld);
const ankle = (b: Body, side: number) => new T.Vector3().setFromMatrixPosition(b.bones[side > 0 ? 11 : 5].matrixWorld);
/** Calls `look` at many moments of an exercise, for each size. */
function watch(move: Move, look: (body: Body, out: ReturnType<typeof held>, t: number) => void) {
  for (const size of sizes) {
    const body = somebody(size),
      out = held();
    for (let time = 0; time < 40; time += 0.37) {
      moves[move](body, { s: s(move), time, out });
      body.bones[0].updateMatrixWorld(true);
      look(body, out, time);
    }
  }
}

test("the hands stay on the bar, whatever the size of the body", () => {
  for (const [move, wide] of [["squat", 0.43], ["deadlift", 0.27], ["bench", 0.36], ["row", 0.19], ["pulldown", 0.35], ["goblet", 0.062]] as const) {
    let worst = 0;
    watch(move, (body, out) => {
      for (const side of [-1, 1]) worst = Math.max(worst, palm(body, side).distanceTo(new T.Vector3(side * wide, 0, 0).applyMatrix4(out.bar)));
    });
    expect([move, worst < 0.035 || worst]).toEqual([move, true]);
  }
});

test("the feet stay on the floor under a weight, and on the pedals", () => {
  for (const move of ["squat", "deadlift", "goblet", "curl", "press", "rest", "lead"] as const) {
    const first = new Map<Body, T.Vector3[]>();
    let worst = 0;
    watch(move, (body) => {
      const now = [-1, 1].map((side) => ankle(body, side));
      if (!first.has(body)) first.set(body, now);
      now.forEach((at, i) => (worst = Math.max(worst, at.distanceTo(first.get(body)![i]), Math.abs(at.y - 0.069 * body.profile.scale))));
    });
    expect([move, worst < 0.012 || worst]).toEqual([move, true]);
  }
  watch("bike", (body, out) => {
    for (const side of [-1, 1]) {
      const a = out.turn + (side > 0 ? 0 : Math.PI),
        y = gear.axle.y + gear.crank * Math.cos(a);
      // The ankle is over the pedal, by the height of the foot and no more.
      const over = ankle(body, side).y - y;
      expect(over).toBeGreaterThan(0.06);
      expect(over).toBeLessThan(0.18);
    }
    expect(saddle(body.profile)).toBeGreaterThan(0.75);
    expect(saddle(body.profile)).toBeLessThan(1.3);
  });
});

test("the weight never goes through the floor or the body", () => {
  watch("deadlift", (_, out) => expect(out.bar.elements[13]).toBeGreaterThan(0.225));
  watch("bench", (body, out) => expect(out.bar.elements[13]).toBeGreaterThan(body.bones[16].getWorldPosition(new T.Vector3()).y + 0.08));
});

test("the one who helps follows the one who lifts, and the physio holds the leg", () => {
  for (const [move, help] of [["bench", "spot"], ["table", "treat"]] as const) {
    const [mate, body] = [somebody(sizes[1]), somebody(sizes[1])],
      out = held();
    for (let time = 0; time < 12; time += 0.5) {
      moves[move](mate, { s: { move, x: 0, z: 0, yaw: 0 }, time, out });
      mate.bones[0].updateMatrixWorld(true);
      moves[help](body, { s: help === "spot" ? { move: help, x: 0, z: -1.42, yaw: 0 } : { move: help, x: -0.7, z: 0.42, yaw: Math.PI / 2 }, time, out: held(), mate: { body: mate, out } });
      body.bones[0].updateMatrixWorld(true);
      for (const side of [-1, 1]) {
        const at = palm(body, side);
        if (help === "spot") expect(Math.abs(at.y - out.bar.elements[13])).toBeLessThan(0.17);
        else expect(Math.min(...[4, 5].map((i) => at.distanceTo(mate.bones[i].getWorldPosition(new T.Vector3()))))).toBeLessThan(0.14);
      }
    }
  }
});
