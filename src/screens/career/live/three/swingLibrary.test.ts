import assert from "node:assert/strict";
import test from "node:test";
import type { MatchMove } from "../../../../types";
import { Layers, type ClipName } from "./clips";
import { movementStyle, strideShape } from "./gait";
import { techniqueFor, strikePose, strikeTravel } from "./kicks";
import { shots, passes, crosses, swingFor, type Swing } from "./swingLibrary";

test("every kick can be selected by a compatible recorded event and survives mirroring and replay", () => {
  const select = (m: MatchMove) => swingFor(m, 124, techniqueFor(m, 124));
  for (const [kind, sets, count] of [
    ["shot", shots, 30],
    ["pass", passes, 30],
    ["cross", crosses, 12],
  ] as const) {
    const all: Swing[] = Object.values(sets).flat();
    const seen = new Set<Swing>();
    for (const [surface, speed, height] of [
      ["inside", 7, 0],
      ["inside", 13, 0],
      ["instep", 26, 0],
      ["outside", 17, 0],
      ["inside", 21, 50],
      ["heel", 9, 0],
    ] as const) {
      for (let frame = 1; frame <= 256; frame++) {
        const m: MatchMove = { kind, frame, slot: 1, surface, left: false, speed, contact: [1200, 3000, height] };
        const take = select(m);
        if (surface === "heel" && kind !== "pass") {
          assert.equal(take, undefined);
          continue;
        }
        assert.ok(take);
        assert.equal(take, select({ ...m, left: true }));
        if (height > 35) assert.ok(sets.volley.includes(take));
        if (surface === "outside") assert.ok(sets.outside.includes(take));
        if (kind === "shot" && surface === "instep") assert.ok(shots.power.includes(take));
        if (kind === "shot" && surface === "inside" && height === 0) assert.ok(shots.placed.includes(take));
        seen.add(take);
      }
    }
    assert.equal(all.length, count);
    assert.equal(seen.size, count);
    assert.deepEqual(seen, new Set(all));
  }
});
test("distinct foot paths and balanced recoveries fit within the live strike window", () => {
  const paths = new Set<string>();
  for (const bank of [shots, passes, crosses])
    for (const [name, set] of Object.entries(bank)) {
      const technique =
        name === "placed" || name === "cutback" ? "sweep" : name === "power" ? "shot" : (name as ReturnType<typeof techniqueFor>);
      for (const form of set) {
        const pose = (t: number) => strikePose(t, 0.72, technique, 0, form);
        assert.equal(pose(-0.32).blend, 0);
        assert.equal(pose(0.46).blend, 0);
        assert.equal(pose(0).blend, 1);
        assert.equal(Math.abs(strikeTravel(0, 0.72, technique, form)), 0);
        const path: number[] = [];
        for (let frame = -19; frame <= 27; frame++) {
          const t = frame / 60;
          const p = pose(t);
          assert.ok(Object.values(p).every(Number.isFinite));
          assert.ok(p.blend >= 0 && p.blend <= 1 && p.lift >= 0 && p.lift < 0.7);
          if (frame % 3 === 0) path.push(...[p.reach, p.out, p.lift].map((v) => Math.round(p.blend * v * 100)));
        }
        paths.add(path.join(","));
      }
    }
  assert.equal(paths.size, 72);
});
test("all 15 forms at each gait are reachable and persist across renders", () => {
  for (const [part, run] of [
    ["walk", 0],
    ["jog", 0.5],
    ["run", 1],
  ] as const) {
    const forms = new Set<object>();
    for (let id = 1; id <= 500; id++) {
      const style = movementStyle(id);
      assert.equal(style[part], movementStyle(id)[part]);
      assert.equal(strideShape(style, run).heel, style[part].heel);
      forms.add(style[part]);
    }
    assert.equal(forms.size, 15);
  }
});
test("layered headers, tackles, touches and keeper actions retain distinct motion and settle back to neutral", () => {
  const layer = new Layers();
  for (const [name, count] of [
    ["header", 6],
    ["jab", 8],
    ["tap", 7],
    ["catch", 6],
    ["pass", 5],
    ["shoot", 5],
    ["cross", 5],
    ["throwIn", 5],
    ["knockOn", 7],
  ] as [ClipName, number][]) {
    const samples = new Set<string>();
    for (let frame = 0; frame < 120; frame++) {
      const event: MatchMove = { kind: "touch", slot: 2, frame };
      layer.reset();
      layer.addMove(name, event, 24, 0, 1, 1);
      samples.add(layer.values.join(","));
      layer.reset();
      layer.addMove(name, event, 24, 1, 1, 1);
      assert.ok(layer.values.every((v) => v === 0));
    }
    assert.equal(samples.size, count);
  }
});
