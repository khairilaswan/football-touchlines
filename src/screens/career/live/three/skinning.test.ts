import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import * as T from "three";
import { parseAthlete, type AthleteMeta } from "./athleteModel";
import { roundJoints, turningCentres } from "./skinning";

const dir = new URL("./maps/athlete/", import.meta.url);
const meta = JSON.parse(readFileSync(new URL("athlete.json", dir), "utf8")) as AthleteMeta;
const file = readFileSync(new URL("athlete.bin", dir));
const bin = file.buffer.slice(file.byteOffset, file.byteOffset + file.byteLength);

test("a point turns round the joint between its bones, and moves plainly on one bone", () => {
  // An upper arm at (0.2, 0.4) with an elbow 25 cm below it, on a trunk.
  const config = [[-1, 0, 0, 0], [0, 0.2, 0.4, 0], [1, 0, -0.25, 0]];
  const bones = [0, 1, 0, 0, 1, 2, 0, 0, 2, 0, 0, 0];
  const weights = [120, 135, 0, 0, 128, 127, 0, 0, 255, 0, 0, 0];
  const centres = turningCentres(config, new Float32Array(9), bones, weights, 3);
  const at = (i: number) => [centres.getX(i), centres.getY(i), centres.getZ(i)].map((v) => +(v * 1.6).toFixed(3));
  assert.deepEqual(at(0), [0.2, 0.4, 0]);
  assert.deepEqual(at(1), [0.2, 0.15, 0]);
  assert.equal(centres.getW(0), 0);
  assert.equal(centres.getW(2), 1);
});

test("every point of the body has a centre inside it, and the armpit keeps the plain mix", () => {
  const { attributes } = parseAthlete(meta, bin).geometry(0, 1);
  const p = attributes.position,
    c = attributes.centre;
  let armpit = 0,
    cap = 0;
  for (let i = 0; i < meta.count; i++) {
    if (c.getW(i) < 1) {
      const far = Math.hypot(p.getX(i) - c.getX(i) * 1.6, p.getY(i) - c.getY(i) * 1.6, p.getZ(i) - c.getZ(i) * 1.6);
      assert.ok(far < 0.42, `point ${i} turns round something ${far} m away`);
    }
    const x = Math.abs(p.getX(i)) - 0.2,
      y = p.getY(i) - 0.439;
    if (Math.abs(p.getZ(i)) > 0.05) continue;
    if (x > -0.06 && x < -0.035 && y < -0.08 && y > -0.14) {
      armpit++;
      assert.equal(c.getW(i), 1);
    } else if (x > 0.03 && x < 0.05 && y > -0.02 && y < 0.03) {
      cap++;
      assert.ok(c.getW(i) < 0.35, `the side of the shoulder is ${c.getW(i)} plain`);
    }
  }
  assert.ok(armpit > 10 && cap > 3, `${armpit} and ${cap} points`);
});

test("the skinning finds every place it changes in the shaders it is meant for", () => {
  for (const shader of [T.ShaderLib.physical, T.ShaderLib.phong, T.ShaderLib.depth]) {
    const out = roundJoints(shader.vertexShader);
    assert.ok(out.includes("attribute vec4 centre"));
    assert.ok(out.includes("mat3 swing"));
    assert.ok(out.includes("swung"));
    assert.ok(!/#include <skin(ning_|normal_)vertex>/.test(shader === T.ShaderLib.depth ? out.replace("#include <skinnormal_vertex>", "") : out));
  }
});
