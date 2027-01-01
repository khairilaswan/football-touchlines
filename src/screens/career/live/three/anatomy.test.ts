import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import * as T from "three";
import type { MatchLook } from "../../../../types";
import { anatomy, deformAthlete } from "./anatomy";
import { skeleton } from "./athlete";
import { parseAthlete, PART, type AthleteMeta } from "./athleteModel";
import { identity } from "./identity";
import { roundJoints, shadowMaterial } from "./skinning";

const dir = new URL("./maps/athlete/", import.meta.url);
const meta = JSON.parse(readFileSync(new URL("athlete.json", dir), "utf8")) as AthleteMeta;
const file = readFileSync(new URL("athlete.bin", dir));
const model = parseAthlete(meta, file.buffer.slice(file.byteOffset, file.byteOffset + file.byteLength));
const attrs = model.geometry(0, -1).attributes;

function fitted(look?: Partial<MatchLook>) {
  const body = anatomy();
  body.fit(identity(31, undefined, look as MatchLook, meta));
  return body;
}

function offset(body: ReturnType<typeof anatomy>, vertex: number, axis: number) {
  let mm = 0;
  for (const k of [0, 1, 2]) {
    const field = attrs["bodyMove" + k];
    mm += field.getComponent(vertex, axis) * 0.25 * body.uniforms.muscleLoad.value[field.getW(vertex)];
  }
  return mm;
}

test("all kits and camera distances share the fields within the WebGL2 attribute budget", () => {
  assert.ok(Object.keys(attrs).length <= 16);
  for (const level of [0, 1, 2, 3]) {
    for (const socks of [0, 1, 2]) {
      const other = model.geometry(level, 2, { socks, boots: 0 }).attributes;
      for (const layer of ["bodyMove", "bodyTurn"]) {
        for (const k of [0, 1, 2]) {
          const field = attrs[layer + k];
          assert.equal(field, other[layer + k]);
          assert.equal(field.count, meta.count);
          assert.equal(field.array.BYTES_PER_ELEMENT, 1);
        }
      }
    }
  }
});

test("the same height can have a different shoulder line, arms and quads without changing the head, hands or studs", () => {
  const lean = fitted({ height_cm: 182, build: "lean", weight_kg: 68, muscularity: 49, shoulder_width: 39 });
  const strong = fitted({ height_cm: 182, build: "powerful", weight_kg: 88, muscularity: 84, shoulder_width: 72 });
  let shoulder = 0, forearm = 0, quad = 0;
  for (let i = 0; i < meta.count; i++) {
    const part = attrs.part.getX(i), y = attrs.position.getY(i), x = attrs.position.getX(i);
    if (part === PART.boots || y > 0.61 || (part === PART.skin && attrs.detail.getY(i) > 0.5)) {
      for (let axis = 0; axis < 3; axis++) assert.equal(offset(strong, i, axis), 0);
    }
    const extra = offset(strong, i, 0) - offset(lean, i, 0);
    if (part === PART.shirt && y > 0.37 && x > 0.2) shoulder = Math.max(shoulder, extra);
    if (part === PART.skin && y > 0.06 && y < 0.14 && x > 0.2) forearm = Math.max(forearm, extra);
    if (part === PART.skin && y < -0.28 && y > -0.36 && x > 0.15) quad = Math.max(quad, extra);
  }
  assert.ok(shoulder > 14 && shoulder < 38 && forearm > 6 && quad > 7, JSON.stringify({ shoulder, forearm, quad }));
  assert.deepEqual(fitted().uniforms.muscleLoad.value, fitted().uniforms.muscleLoad.value);
});

test("flexion drives only the working side, and returning to rest releases it without drift", () => {
  const body = fitted(), { bones } = skeleton(meta.config, meta.arms);
  body.pose(bones);
  const idle = body.uniforms.muscleLoad.value.slice();
  bones[7].rotation.y = 1.42;
  body.pose(bones);
  assert.deepEqual(body.uniforms.muscleLoad.value, idle, "forearm roll alone does not bend the elbow");
  bones[7].rotation.set(-1.55, 0, 0);
  bones[4].rotation.x = 1.8;
  bones[5].rotation.x = 0.62;
  bones[6].rotation.z = -1.6;
  bones[8].rotation.y = -0.73;
  body.grip.x = 0.92;
  body.pose(bones);
  const loaded = body.uniforms.muscleLoad.value.slice();
  const largest = (lo: number, hi: number) => {
    let change = 0;
    for (let i = 0; i < meta.count; i++) {
      const y = attrs.position.getY(i);
      if (y < lo || y > hi) continue;
      const layer = attrs.bodyMove2;
      const shift = Math.abs((loaded[layer.getW(i)] - idle[layer.getW(i)]) * layer.getZ(i) * 0.25);
      if (attrs.position.getX(i) > 0) assert.equal(shift, 0);
      change = Math.max(change, shift);
    }
    return change;
  };
  assert.ok(largest(0.23, 0.32) > 5 && largest(-0.46, -0.3) > 4 && largest(-0.7, -0.52) > 3);
  for (const bone of bones) bone.quaternion.identity();
  body.grip.x = 0;
  body.pose(bones);
  assert.deepEqual(body.uniforms.muscleLoad.value, idle);
  body.breathe(1, 0.62, 1, 1);
  const inhale = body.uniforms.muscleLoad.value.slice();
  body.breathe(2, 0.62, 1, 1);
  assert.notDeepEqual(body.uniforms.muscleLoad.value, inhale);
  body.breathe(1, 0.62, 1, 1);
  assert.deepEqual(body.uniforms.muscleLoad.value, inhale);
});

test("the hand, muscle and depth shaders use one pose before the joint turn", () => {
  const body = fitted(), depth = shadowMaterial(body.uniforms);
  const shader = { vertexShader: T.ShaderLib.depth.vertexShader, uniforms: {} as Record<string, T.IUniform> };
  depth.onBeforeCompile(shader as Parameters<typeof depth.onBeforeCompile>[0], {} as T.WebGLRenderer);
  assert.equal(shader.uniforms.muscleLoad.value, body.uniforms.muscleLoad.value);
  assert.equal(shader.uniforms.palmGrip.value, body.grip);
  for (const src of [shader.vertexShader, ...[T.ShaderLib.physical, T.ShaderLib.phong].map((s) => roundJoints(deformAthlete(s.vertexShader)))]) {
    assert.ok(src.includes("mat2 distal") && src.includes("mat2 oppose"));
    assert.ok(src.indexOf("vec3 bodyShift=") < src.indexOf("transformed+=bodyShift"));
    assert.ok(src.indexOf("transformed+=bodyShift") < src.indexOf("vec3 swung="));
    assert.ok(src.includes("objectNormal=normalize(bodyNormal)"));
  }
  depth.dispose();
});
