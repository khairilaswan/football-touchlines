import { afterEach, beforeEach, expect, spyOn, test } from "bun:test";
import * as T from "three";
import { Blocks } from "../../screens/career/live/three/surfaces";
import { presets } from "../../screens/career/live/three/quality";
import type { FacilitiesView } from "../types";
import { Structure } from "./architecture";
import { budgets } from "./budget";
import { paintLayer } from "./generator";
import { landscape } from "./landscape";
import { layers, type Layer, mapped, surfaces, type Mapped } from "./layers";
import { coat, palette } from "./materials";
import { Parts } from "./parts";
import { estatePlan, type Identity } from "./plan";

const plain = () => palette(budgets.low, () => {});
const finishOf = (mesh: T.Mesh) => Array.from(mesh.geometry.attributes.finish.array);
const settled = () => new Promise((resolve) => setTimeout(resolve, 20));

const { document, Worker } = globalThis;
beforeEach(() => {
  // Only the leaves and signs draw on a canvas. Their pixels do not matter here.
  const pen = new Proxy({}, { get: () => () => ({}), set: () => true });
  globalThis.document = { createElement: () => ({ getContext: () => pen }) } as unknown as Document;
});
afterEach(() => {
  Object.assign(globalThis, { document, Worker });
});

test("a structure records the surface and wear of every box in order, in one draw", () => {
  const s = new Structure(plain(), 0.5),
    scene = new T.Scene();
  s.box(0, 0, 0, 1, 1, 1, 0xffffff);
  s.use("brick");
  s.box(0, 1, 0, 1, 1, 1, 0xff0000);
  s.box(0, 2, 0, 1, 1, 1, 0xff0000);
  s.wear = 0;
  s.use("glass");
  s.box(0, 3, 0, 1, 1, 1, 0x0000ff);
  s.finish(scene);
  expect(s.root.children.length).toBe(1);
  const [paint, brick, glass] = (["paint", "brick", "glass"] as const).map((name) => surfaces.indexOf(name));
  expect(finishOf(s.root.children[0] as T.Mesh)).toEqual([paint, 0.5, brick, 0.5, brick, 0.5, glass, 0]);
});

test("adopted boxes take their surface from their colour and keep it", () => {
  const blocks = new Blocks(),
    s = new Structure(plain());
  blocks.add(0, 0, 0, 1, 1, 1, 0x894a39);
  blocks.add(0, 0, 0, 1, 1, 1, 0x123456);
  const mesh = blocks.build(new T.Group(), false)!;
  s.adopt(mesh, (colour) => (colour === 0x894a39 ? "brick" : "steel"));
  expect(finishOf(mesh)).toEqual([surfaces.indexOf("brick"), 0, surfaces.indexOf("steel"), 0]);
  const tone = new T.Color();
  mesh.getColorAt(1, tone);
  expect(tone.getHex()).toBe(0x123456);
});

test("free shapes carry one surface, wear and colour on every vertex", () => {
  const box = coat(new T.PlaneGeometry(2, 2), "bark", 0xffffff, 0.25);
  expect(Array.from(box.attributes.finish.array)).toEqual(Array.from({ length: 8 }, (_, i) => (i % 2 ? 0.25 : surfaces.indexOf("bark"))));
  expect(Array.from(box.attributes.color.array)).toEqual(new Array(12).fill(1));
});

const linear = (byte: number) => new T.Color().setRGB(byte / 255, 0, 0, T.SRGBColorSpace).r;
test("every painted layer keeps the average of the table and joins at its edges", () => {
  const n = 128;
  expect(surfaces.at(-1)).toBe("glass");
  expect(mapped.length).toBe(surfaces.length - 1);
  for (const name of mapped) {
    const { colour, relief } = paintLayer(name, n);
    for (let c = 0; c < 3; c++) {
      let sum = 0;
      for (let i = c; i < colour.length; i += 4) sum += linear(colour[i]);
      expect(Math.abs(sum / (n * n) / layers[name].albedo[c] - 1)).toBeLessThan(0.02);
    }
    // Step from each row and column to the next one. The step around the edge
    // may not stand out from those inside, also with joints and grooves.
    const step = (a: (k: number) => number, b: (k: number) => number) => {
      let sum = 0;
      for (let k = 0; k < n; k++) for (const map of [colour, relief]) sum += Math.abs(map[a(k) * 4] - map[b(k) * 4]);
      return sum;
    };
    const rows = Array.from({ length: n }, (_, y) =>
      step(
        (k) => y * n + k,
        (k) => ((y + 1) % n) * n + k,
      ),
    );
    const columns = Array.from({ length: n }, (_, x) =>
      step(
        (k) => k * n + x,
        (k) => k * n + ((x + 1) % n),
      ),
    );
    for (const steps of [rows, columns]) expect(steps.pop()!).toBeLessThanOrEqual(Math.max(...steps) * 1.15);
  }
});

test("the tones of bricks, flags and tiles change at the painted joints", () => {
  const n = 256;
  for (const name of mapped) {
    const { pieces, repeat }: Layer = layers[name];
    if (!pieces) continue;
    const [across, up, shift] = pieces,
      { relief } = paintLayer(name, n);
    // Copies of a map move by whole pieces too, and keep the shift of the rows.
    expect([name, repeat[0] % 1, (up / repeat[1]) % (shift ? 2 : 1), across / repeat[0] > 1]).toEqual([name, 0, 0, false]);
    const depth = (u: number, v: number) => relief[(Math.floor(v * n) * n + (Math.floor(u * n) % n)) * 4 + 3];
    let joint = 0,
      middle = 0;
    for (let row = 0; row < up; row++)
      for (let k = 0; k < across; k++) {
        const u = (k + 1 - shift * (row % 2)) / across;
        joint += depth(u, (row + 0.5) / up);
        middle += depth(u + 0.5 / across, (row + 0.5) / up);
      }
    // Sheets of cladding meet in a flat groove, where nothing is lower.
    expect([name, joint < middle]).toEqual([name, name !== "cladding"]);
  }
});

test("the same club always gets the same town", () => {
  const kinds = ["stadium", "pitch", "training_ground", "training_equipment", "medical_centre", "gym"];
  kinds.push("locker_room", "office", "canteen", "club_shop", "team_bus", "guest_house");
  const facilities = kinds.map((kind) => ({ kind, level: 1, condition: 80 }));
  const view = { club: "United", stadium: null, training_ground: "", situations: [], facilities } as unknown as FacilitiesView;
  const town = (id: number) => {
    const scene = new T.Scene(),
      batches: number[][] = [];
    const trees = landscape(scene, estatePlan(view, { id } as Identity), plain(), new Parts(scene).group, () => {});
    // Without those of the country around.
    batches.push(trees.filter(({ y }) => y === undefined).flatMap(({ x, z, r }) => [x, z, r]));
    scene.traverse((o) => {
      if (o instanceof T.InstancedMesh) batches.push(Array.from(o.instanceMatrix.array));
    });
    return batches;
  };
  expect(town(12)).toEqual(town(12));
  expect(town(12)).not.toEqual(town(13));
  // The trees stand where they stood before the surfaces had maps.
  expect(town(12)[0].length / 3).toBe(464);
});

test("each preset spends at least as much as the one below it", () => {
  const order = ["low", "medium", "high", "ultra"] as const;
  expect(Object.keys(budgets)).toEqual(expect.arrayContaining(Object.keys(presets)));
  expect(budgets.low).toMatchObject({ maps: 0, reflections: false, rooms: false });
  for (const [i, name] of order.entries()) {
    const { maps, ...rest } = budgets[name];
    expect(maps === 0 || Number.isInteger(Math.log2(maps))).toBe(true);
    if (!i) continue;
    const below = budgets[order[i - 1]];
    expect(maps).toBeGreaterThanOrEqual(below.maps);
    for (const key of Object.keys(rest) as (keyof typeof rest)[]) expect(Number(rest[key])).toBeGreaterThanOrEqual(Number(below[key]));
  }
});

function shaderOf(material: T.Material) {
  const { vertexShader, fragmentShader } = T.ShaderLib.standard;
  const shader = { uniforms: {} as Record<string, T.IUniform>, vertexShader, fragmentShader };
  material.onBeforeCompile(shader as unknown as T.WebGLProgramParametersWithUniforms, null as unknown as T.WebGLRenderer);
  return shader;
}
test("the shader still finds every place in three.js that it extends", () => {
  const { vertexShader, fragmentShader } = shaderOf(plain().box);
  expect(vertexShader).toContain("vCoat =");
  for (const part of [
    "int coat =",
    "clamp(coatRough",
    "= coatMetal;",
    "vec2 slope =",
    "float mirror =",
    "specularColor = vec3",
    "relief.b,material",
  ])
    expect(fragmentShader).toContain(part);
});

const small = { ...budgets.high, maps: 16 };
const mapSize = (p: ReturnType<typeof plain>) => shaderOf(p.box).uniforms.coatColour.value.image.width;
class Painter {
  onmessage?: (e: { data: unknown }) => void;
  terminate() {}
  postMessage({ surface, size }: { surface: Mapped; size: number }) {
    queueMicrotask(() => this.onmessage?.({ data: paintLayer(surface, size) }));
  }
}
test("plain colours stay when the maps fail, and the next viewer tries again", async () => {
  const warn = spyOn(console, "warn").mockImplementation(() => {});
  let changes = 0;
  globalThis.Worker = class {
    constructor() {
      throw new Error("blocked");
    }
  } as unknown as typeof Worker;
  const first = palette(small, () => changes++);
  await settled();
  expect([changes, mapSize(first), warn.mock.calls.length]).toEqual([0, 1, 1]);
  warn.mockRestore();

  globalThis.Worker = Painter as unknown as typeof Worker;
  const second = palette(small, () => changes++),
    closed = palette(small, () => changes++);
  closed.dispose();
  await settled();
  expect([changes, mapSize(second), mapSize(closed)]).toEqual([1, 16, 1]);
});
