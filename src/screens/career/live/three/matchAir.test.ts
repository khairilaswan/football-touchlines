import assert from "node:assert/strict";
import test from "node:test";
import * as T from "three";
import { daylight } from "./daylight";
import { broadcastLens } from "./lens";
import { lights } from "./lighting";
import { airProfile, matchAir } from "./matchAir";
import { presets, type Quality } from "./quality";

const renderer = { capabilities: { maxTextureSize: 8192 }, extensions: { has: () => false } } as unknown as T.WebGLRenderer;
const evening = daylight({
  visuals: { date: "2026-05-02", kickoff: 1185, place: { nation: "ENG", latitude: 51.5, longitude: -0.12 } },
}, "rain");

function match(quality: Quality, fixtures?: [number, number, number][]) {
  const scene = new T.Scene(), camera = new T.PerspectiveCamera();
  const q = presets[quality];
  const air = matchAir(105, 68, "rain", evening.floodlit, q, camera);
  const light = lights(scene, 105, 68, evening, "rain", q, renderer, fixtures, undefined, air);
  return { scene, camera, air, light };
}

test("only one fog path is active and Low keeps its direct render", () => {
  const low = match("low");
  assert.equal(low.air, undefined);
  assert.ok(low.scene.fog instanceof T.FogExp2);
  assert.ok(low.scene.fog.density > 0);
  for (const tier of ["medium", "high", "ultra"] as const) {
    const { scene, air, camera } = match(tier);
    assert.equal(scene.fog, null);
    assert.ok(air);
    camera.position.set(44, 1.7, 28);
    assert.deepEqual(air.uniforms.observer.value.toArray(), [44, 1.7, 28]);
    assert.ok(!scene.children.some((m) => m instanceof T.Mesh && m.geometry instanceof T.CylinderGeometry));
  }
});

test("static lamps keep a stable world ray and history transform through the temporal sample cycle", () => {
  const { air, camera, scene } = match("high");
  camera.position.set(30, 12, 73);
  camera.lookAt(52, 1, 30);
  camera.setViewOffset(1600, 900, 100, 40, 1200, 720);
  camera.updateMatrixWorld();
  const point = new T.Vector3(47, 2, 33);
  const screen = point.clone().project(camera);
  const sampling = new Set<number>();
  let frames = 0;
  const output = {
    ...renderer,
    capabilities: { maxSamples: 4 },
    domElement: { width: 1200, height: 720 },
    getContext: () => ({ getInternalformatParameter: () => [4] }),
    setRenderTarget() {},
    render(object: T.Mesh<T.BufferGeometry, T.ShaderMaterial>) {
      const u = object.material?.uniforms;
      if (!u?.inverseVP) return;
      sampling.add(camera.projectionMatrix.elements[8]);
      const hit = screen.clone().applyMatrix4(u.inverseVP.value);
      assert.ok(hit.distanceTo(point) < 1e-8);
      if (frames > 0) assert.ok(hit.applyMatrix4(u.previousView.value).distanceTo(screen) < 1e-8);
      frames++;
    },
  } as unknown as T.WebGLRenderer;
  const lens = broadcastLens(output, camera, presets.high, { film: true, air, night: true, weather: "rain" });
  for (let i = 0; i < 5; i++) lens.render(scene, "broadcast", 60, 1 / 60);
  lens.dispose();
  assert.equal(frames, 5);
  assert.ok(sampling.size > 1);
});

test("scattering follows real lamps and does not invent beams at missing or malformed fixtures", () => {
  const { air } = match("high", [[4, 21, -3], [90, 35, 70], [NaN, 24, 0], [15, 0, 20]]);
  const { lampOrigins, lampAxes } = air!.uniforms;
  for (const i of [0, 1]) {
    const axis = lampAxes.value[i];
    const target = lampOrigins.value[i].clone().addScaledVector(new T.Vector3(axis.x, axis.y, axis.z), axis.w);
    assert.ok(target.distanceTo(new T.Vector3(52.5, 0, 34)) < 1e-6);
  }
  assert.deepEqual(lampOrigins.value[0].toArray(), [4, 21, -3]);
  assert.ok(lampAxes.value.slice(2).every((a) => a.w === 0));
  air!.fixtures([]);
  assert.ok(lampAxes.value.every((a) => a.w === 0));
});

test("replay seeks restore air colour, lamp strength and forward scattering without history", () => {
  const { air, light } = match("high");
  const { airDensity, airColour, sunlight } = air!.uniforms;
  const state = (minute: number) => {
    light(minute);
    return [airDensity.value.z, ...airColour.value.toArray(), ...sunlight.value.toArray()];
  };
  const early = state(1185), late = state(1300);
  assert.ok(late[0] > early[0]);
  assert.deepEqual(state(1185), early);
  assert.deepEqual(state(1300), late);
  const day = matchAir(105, 68, "clear", false, presets.high, new T.PerspectiveCamera())!;
  day.update(new T.Vector3(0, 1, 0), 1, 1, 1);
  assert.equal(day.uniforms.airDensity.value.z, 0);
});

test("weather progressively reduces visibility at the far touchline", () => {
  const profiles = ["wind", "clear", "overcast", "rain", "snow"].map(airProfile);
  for (let i = 1; i < profiles.length; i++) {
    assert.ok(profiles[i].extinction > profiles[i - 1].extinction);
    assert.ok(profiles[i].scatter > profiles[i - 1].scatter);
  }
  assert.deepEqual(airProfile("unknown"), airProfile("clear"));
});
