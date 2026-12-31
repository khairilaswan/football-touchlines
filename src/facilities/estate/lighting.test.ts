import { expect, test } from "bun:test";
import { readFileSync } from "node:fs";
import * as T from "three";
import { athleteSurface } from "../../screens/career/live/three/athleteSurface";
import { pixelOffsets } from "../../screens/career/live/three/lens";
import { airTable, sunTint } from "./atmosphere";
import { budgets } from "./budget";
import { movingMaps, patchFor, serves, snap, sunAxes } from "./cascades";
import { presets, type Quality } from "../../screens/career/live/three/quality";
import { guests, outdoors } from "./lighting";
import { Settle } from "./settle";

function cameraAt(position: number[], look: number[]) {
  const camera = new T.PerspectiveCamera(40, 16 / 9, 0.6, 9000);
  camera.position.fromArray(position);
  camera.lookAt(...(look as [number, number, number]));
  camera.updateMatrixWorld();
  return camera;
}

test("shadow maps grow from the near one outwards and hold what the camera sees first", () => {
  for (const count of [1, 3, 4]) {
    const reaches = movingMaps(count);
    // Every set but the single map ends with a still map of the whole estate.
    expect(reaches.length).toBe(count === 1 ? 1 : count - 1);
    expect(reaches).toEqual([...reaches].sort((a, b) => a - b));
  }
  expect(movingMaps(0)).toEqual([]);
  const walker = cameraAt([0, 1.7, 0], [0, 1.6, -10]);
  for (const reach of movingMaps(4)) {
    const { centre, radius } = patchFor(walker, reach);
    for (const far of [0.05, 0.5, 0.95]) expect(centre.distanceTo(new T.Vector3(0, 0, -far * reach))).toBeLessThan(radius);
  }
});

test("from the air a map lies on the ground in view and grows with the distance", () => {
  const low = patchFor(cameraAt([0, 60, 60], [0, 0, 0]), 17),
    high = patchFor(cameraAt([0, 240, 240], [0, 0, 0]), 17);
  expect(high.radius).toBeGreaterThan(low.radius * 2);
  expect(high.centre.distanceTo(new T.Vector3())).toBeLessThan(high.radius);
});

test("a shadow map stays until the view has moved a good step or zoomed", () => {
  const patch = { centre: new T.Vector3(), radius: 20 };
  expect(serves(undefined, patch)).toBe(false);
  expect(serves(patch, { centre: new T.Vector3(1, 0, 1), radius: 20 })).toBe(true);
  expect(serves(patch, { centre: new T.Vector3(5, 0, 0), radius: 20 })).toBe(false);
  expect(serves(patch, { centre: new T.Vector3(), radius: 28 })).toBe(false);
});

test("snapped shadow maps share one grid of texels and move by less than one", () => {
  const sun = new T.Vector3(-230, 220, 162),
    axes = sunAxes(sun),
    texel = 0.037;
  expect(axes.right.dot(axes.up)).toBeCloseTo(0, 10);
  expect(axes.up.dot(sun)).toBeCloseTo(0, 10);
  for (const at of [new T.Vector3(12.3, 1, -7.7), new T.Vector3(-150.01, 8, 44.4)]) {
    const moved = snap(at, axes, texel);
    expect(moved.distanceTo(at)).toBeLessThan(texel);
    for (const axis of [axes.right, axes.up]) {
      const steps = moved.dot(axis) / texel;
      expect(Math.abs(steps - Math.round(steps))).toBeLessThan(1e-6);
    }
  }
});

test("a still view draws one moving frame and its smooth ones, then stops", () => {
  const settle = new Settle(3),
    places: number[] = [];
  while (!settle.done) places.push(settle.next(false));
  expect(places).toEqual([0, 1, 2, 3]);
  settle.restart();
  expect(settle.done).toBe(false);
  expect([settle.next(true), settle.next(true), settle.next(false)]).toEqual([0, 0, 1]);
});

test("the frames of a still picture have even places around the centre of the pixel", () => {
  for (const { settle } of [budgets.medium, budgets.high, budgets.ultra]) {
    const places = pixelOffsets(settle);
    expect(new Set(places.map(String)).size).toBe(settle);
    for (const axis of [0, 1]) {
      expect(Math.abs(places.reduce((sum, at) => sum + at[axis], 0))).toBeLessThan(1e-9);
      expect(Math.max(...places.map((at) => Math.abs(at[axis])))).toBeLessThan(0.6);
    }
  }
});

test("a high sun is white and a low one red, and the clear sky is blue", () => {
  const [r, g, b] = sunTint(1, 1),
    [lowR, , lowB] = sunTint(0.05, 1);
  expect(b / r).toBeGreaterThan(0.7);
  expect(g).toBeLessThan(1);
  expect(lowB / lowR).toBeLessThan(0.35);
  const table = Array.from(airTable(0.6, 1, 5), T.DataUtils.fromHalfFloat);
  expect(table.every((value) => Number.isFinite(value) && value >= 0)).toBe(true);
  // Half of the clean-air part lies far above the horizon.
  const zenith = 63 * 32 * 4;
  expect(table[zenith + 2]).toBeGreaterThan(table[zenith] * 2);
});

test("the light finds every place in the shaders of three.js that it replaces", () => {
  for (const [name, budget] of Object.entries(budgets))
    for (const lib of ["standard", "lambert", "basic"] as const) {
      const { vertexShader, fragmentShader } = T.ShaderLib[lib];
      const shader = { uniforms: {}, vertexShader, fragmentShader } as unknown as T.WebGLProgramParametersWithUniforms;
      outdoors(shader, budget);
      expect(shader.vertexShader).toContain("vAway = mvPosition");
      expect(shader.fragmentShader).toContain("hazed(gl_FragColor.rgb)");
      for (const gone of ["<fog_fragment>", "<fog_pars_fragment>", "<shadowmap_pars_fragment>", "undefined"])
        expect(shader.fragmentShader).not.toContain(gone);
      if (lib === "basic") continue;
      expect(shader.fragmentShader.includes("directLight.color *= sunlight(")).toBe(name !== "low");
      // Lamps of rooms and the sky light of three.js still work.
      expect(shader.fragmentShader).toContain("pointLights[ i ]");
      expect(shader.fragmentShader).toContain("irradiance = irradiance*open");
      expect(shader.fragmentShader).not.toContain("directionalLights[ i ]");
    }
});

test("no player needs more textures than Direct3D allows, in any quality", () => {
  const meta = JSON.parse(readFileSync(new URL("../../screens/career/live/three/maps/athlete/athlete.json", import.meta.url), "utf8"));
  const art = { meta, skins: [new T.Texture()] } as unknown as Parameters<typeof athleteSurface>[0];
  const before = globalThis.document;
  globalThis.document = { createElement: () => ({ getContext: () => null }) } as unknown as Document;
  try {
    for (const quality of Object.keys(budgets) as Quality[]) {
      const { material } = athleteSurface(art, presets[quality], false);
      const { vertexShader, fragmentShader } = T.ShaderLib[material instanceof T.MeshPhysicalMaterial ? "physical" : "phong"];
      const shader = { uniforms: {}, vertexShader, fragmentShader } as unknown as T.WebGLProgramParametersWithUniforms;
      material.onBeforeCompile(shader, undefined as never);
      outdoors(shader, guests(budgets[quality]));
      const own = [...shader.fragmentShader.matchAll(/uniform [^;(]*sampler\w+ ([^;]+);/g)]
        .filter(([line, name]) => !fragmentShader.includes(line) && name !== "mirrorMap")
        .flatMap(([, names]) => names.split(","))
        .map((name) => +(name.match(/\[(\d+)\]/)?.[1] ?? 1));
      expect(own.length).toBeGreaterThan(8);
      // One more for the reflections of three.js.
      expect(own.reduce((a, b) => a + b, 1), quality).toBeLessThanOrEqual(16);
    }
  } finally {
    globalThis.document = before;
  }
});
