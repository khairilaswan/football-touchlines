import assert from "node:assert/strict";
import test from "node:test";
import * as T from "three";
import { skeleton } from "./athlete";
import { anatomy, deformAthlete } from "./anatomy";
import { dressVertex } from "./kitFabric";
import { kitMotion } from "./kitMotion";
import { roundJoints, shadowMaterial } from "./skinning";

test("independent sleeve and shorts responses follow the final pose, pause and settle", () => {
  const { bones } = skeleton(), kit = kitMotion(2);
  const { leftLag, rightLag, rightPull } = kit.uniforms;
  kit.sample(bones, 540, 0);
  bones[6].rotation.x = -.78;
  bones[9].rotation.x = -.99;
  bones[10].rotation.x = .57;
  kit.sample(bones, 540, 1 / 60);
  assert.ok(rightPull.value.x > .6 && rightLag.value.y < -.4 && leftLag.value.z < -.4);
  assert.equal(leftLag.value.y, 0);
  assert.equal(rightLag.value.z, 0);
  const frozen = rightLag.value.clone();
  for (let i = 0; i < 8; i++) kit.sample(bones, 540, 1 / 60);
  assert.deepEqual(rightLag.value, frozen);
  for (let i = 2; i < 80; i++) kit.sample(bones, 540, i / 60);
  assert.ok(rightLag.value.length() + leftLag.value.length() < .00001);
});

test("distant and Low kits retain the pose without simulating inertia", () => {
  const { bones } = skeleton();
  for (const [detail, pixels] of [[0, 1600], [1, 160], [2, 80], [2, 375]]) {
    const kit = kitMotion(detail);
    bones[3].rotation.x = 0;
    kit.sample(bones, pixels, 1);
    bones[3].rotation.x = -1;
    kit.sample(bones, pixels, 1.02);
    assert.ok(kit.uniforms.rightPull.value.z > .8);
    assert.equal(kit.uniforms.rightLag.value.length() > 0, pixels === 375);
    kit.sample(bones, 65, 1.04);
    bones[3].rotation.x = .4;
    kit.sample(bones, 600, 1.05);
    assert.equal(kit.uniforms.rightLag.value.length(), 0);
  }
});

test("walkout time drives cloth before kickoff and history never crosses a replay cut", () => {
  const kit = kitMotion(2), { bones } = skeleton();
  const lag = kit.uniforms.rightLag.value;
  kit.sample(bones, 360, 0, 0);
  bones[6].rotation.x = 1;
  kit.sample(bones, 360, 0, .02);
  assert.ok(lag.length() > 0);
  kit.sample(bones, 360, .04);
  assert.equal(lag.length(), 0);
  for (const [a, b] of [[.1, .08], [.12, 4], [4.1, 4.12], [4.15, 4.17]]) {
    bones[6].rotation.x = -1;
    kit.sample(bones, 360, a);
    assert.ok(lag.length() > 0);
    if (a === 4.1) bones[0].position.z += 20;
    if (a === 4.15) kit.reset();
    bones[6].rotation.x = 1;
    kit.sample(bones, 360, b);
    assert.equal(lag.length(), 0);
  }
});

test("the damped cloth modes stay bounded and track the same sprint across frame rates", () => {
  function stride(hz: number) {
    const kit = kitMotion(2), { bones } = skeleton();
    const frames: number[][] = [];
    for (let i = 0; i <= hz; i++) {
      const swing = Math.sin(i / hz * 12);
      bones[6].rotation.x = .86 * swing;
      bones[3].rotation.x = -.95 * swing;
      kit.sample(bones, 520, i / hz);
      const values = kit.uniforms.rightLag.value.toArray();
      assert.ok(values.every((v) => Math.abs(v) <= 1));
      if (i % (hz / 30) === 0) frames.push(values);
    }
    return frames;
  }
  const reference = stride(120);
  for (const hz of [30, 60]) {
    stride(hz).forEach((values, i) => values.forEach((v, j) => assert.ok(Math.abs(v - reference[i][j]) < .055)));
  }
});

test("garment displacement and the same pose uniforms reach colour and depth before skinning", () => {
  const kit = kitMotion(2), depth = shadowMaterial(anatomy().uniforms, kit.uniforms);
  const shader = { vertexShader: T.ShaderLib.depth.vertexShader, uniforms: {} as Record<string, T.IUniform> };
  depth.onBeforeCompile(shader as Parameters<typeof depth.onBeforeCompile>[0], {} as T.WebGLRenderer);
  assert.equal(shader.uniforms.leftLag, kit.uniforms.leftLag);
  const colours = [T.ShaderLib.physical, T.ShaderLib.phong].map((s) => roundJoints(dressVertex(deformAthlete(s.vertexShader))));
  for (const source of [shader.vertexShader, ...colours]) {
    const shift = source.indexOf("transformed+=bodyShift");
    const cloth = source.indexOf("vec3 lag=mix(rightLag");
    assert.ok(shift >= 0 && shift < cloth && cloth < source.indexOf("vec3 swung="));
  }
  depth.dispose();
});
