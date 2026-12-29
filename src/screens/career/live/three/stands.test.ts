import { afterAll, beforeAll, expect, test } from "bun:test";
import * as T from "three";
import { layers, mapped, surfaces } from "../../../../facilities/estate/layers";
import { palette } from "../../../../facilities/estate/materials";
import type { Bowl, Stand } from "../../../../facilities/estate/stadium";
import { presets } from "./quality";
import { buildStands, decks, masts, room } from "./stands";
import { bank, seatMaterial, skylight, standFinish, step, surfaceOf } from "./standSurfaces";

const { document } = globalThis;
beforeAll(() => {
  // Signs draw on a canvas. Their pixels do not matter here.
  const pen = new Proxy({}, { get: () => () => ({ addColorStop() {} }), set: () => true });
  globalThis.document = { createElement: () => ({ getContext: () => pen }) } as unknown as Document;
});
afterAll(() => {
  Object.assign(globalThis, { document });
});

const L = 105,
  W = 68;
const side = (capacity: number, cover = 100): Stand => ({
  name: "Stand",
  capacity,
  tiers: capacity > 20000 ? 3 : capacity > 5000 ? 2 : 1,
  cover,
  colour: "#8c1d2f",
  hospitality: false,
});
function ground(capacity: number, change: Partial<Bowl> = {}, covers = [100, 100, 100, 100]): Bowl {
  return {
    sides: [0.35, 0.2, 0.25, 0.2].map((share, i) => side(Math.floor(capacity * share), covers[i])),
    style: "contemporary",
    corners: [true, true, true, true],
    screens: 1,
    towers: true,
    tunnel: true,
    dugouts: false,
    digital: true,
    ...change,
  };
}
const team = { club_id: 7, name: "Home", short_name: "HOM", kit_primary: "#8c1d2f", kit_secondary: "#ffffff" };
function build(design: Bowl, finish?: ReturnType<typeof standFinish>) {
  const scene = new T.Scene(),
    capacity = design.sides.reduce((n, s) => n + s.capacity, 0);
  const venue = {
    home: team,
    away: { ...team, name: "Away", kit_primary: "#1d4fa8" },
    stadium: "Ground",
    attendance: 0,
    away_attendance: 0,
    visuals: { capacity, covered_pct: 100, bowl: { design, closed: [false, false, false, false] } },
  };
  buildStands(scene, venue, L, W, false, null, presets.high, undefined, finish);
  return scene;
}
const batches = (scene: T.Scene) => scene.children.filter((o): o is T.InstancedMesh => o instanceof T.InstancedMesh && !!o.userData.paints);
const paints = (scene: T.Scene) => batches(scene).flatMap((mesh) => mesh.userData.paints as number[]);
/** The far side of every box, from the edge of the pitch. */
function reach(scene: T.Scene) {
  const place = new T.Matrix4(),
    box = new T.Box3(),
    all = new T.Box3();
  for (const mesh of batches(scene))
    for (let i = 0; i < mesh.count; i++) {
      mesh.getMatrixAt(i, place);
      all.union(box.set(new T.Vector3(-0.5, -0.5, -0.5), new T.Vector3(0.5, 0.5, 0.5)).applyMatrix4(place));
    }
  return all;
}

test("bigger grounds get deeper stands, and still fit the stadium plot", () => {
  const depth = (capacity: number) => {
    const last = decks(side(capacity), L, room(L, W, 0)).at(-1)!;
    return last.depth + last.rows * 0.8;
  };
  expect(depth(1000)).toBeLessThan(6);
  expect(depth(7000)).toBeGreaterThan(20);
  expect(depth(20000)).toBeGreaterThan(depth(7000));
  for (const [l, w] of [[90, 45], [105, 68], [120, 90]])
    for (const i of [0, 1])
      for (const seats of [50, 5001, 20000, 20001, 60000]) {
        const space = room(l, w, i);
        const last = decks(side(seats), i ? w : l, space).at(-1)!;
        expect(last.depth + last.rows * 0.8).toBeLessThanOrEqual(space + 0.001);
      }
  const box = reach(build(ground(90000, { style: "arena", towers: false })));
  expect(box.max.x - box.min.x).toBeLessThan(190);
  expect(box.max.z - box.min.z).toBeLessThan(154);
});

test("everyone below an upper deck can stand up, and no deck is a tower", () => {
  for (const seats of [5001, 12000, 20000, 31500, 60000])
    for (const space of [20, 27, 30]) {
      const levels = decks(side(seats), L, space);
      for (let i = 1; i < levels.length; i++) {
        const below = levels[i - 1],
          row = Math.min(below.rows - 1, Math.floor((levels[i].depth - below.depth) / 0.8));
        expect(levels[i].base - 0.48 - (below.base + row * below.rise)).toBeGreaterThan(2.4);
      }
      const top = levels.at(-1)!;
      if (space >= 27 && levels.length === 2) expect(top.base + top.rows * top.rise).toBeLessThan(25);
    }
});

test("the estate and a match build the same parts, with and without surfaces", () => {
  const plain = build(ground(32000)),
    finish = standFinish("low", { night: false, wet: false }),
    match = build(ground(32000), finish);
  expect(paints(match)).toEqual(paints(plain));
  // Masts and trusses belong to the frame, clear roof panels to the details.
  expect(paints(plain)).toContain(0x4a546b);
  expect(paints(plain)).toContain(0x919fad);
  expect(paints(plain)).toContain(skylight);
  finish.dispose();
});

test("each box keeps the surface of the paint it was given, however dark it stands", () => {
  expect(surfaceOf(0x894a39)).toBe("brick");
  expect(step.map(surfaceOf)).toEqual(["concrete", "concrete"]);
  expect(surfaceOf(bank)).toBe("lawn");
  expect(surfaceOf(0x8c1d2f)).toBe("paint");
  const { Worker } = globalThis;
  // No worker: the surfaces keep their plain colours, as on a computer that cannot start one.
  Object.assign(globalThis, { Worker: undefined });
  const finish = standFinish("high", { night: false, wet: true });
  const scene = build(ground(32000, { style: "heritage" }), finish);
  const dressed = batches(scene).filter((mesh) => mesh.geometry.attributes.finish);
  expect(dressed.length).toBeGreaterThan(2);
  for (const mesh of dressed)
    (mesh.userData.paints as number[]).forEach((colour, i) => {
      expect(mesh.geometry.attributes.finish.getX(i)).toBe(surfaces.indexOf(surfaceOf(colour)));
      expect(mesh.geometry.attributes.finish.getY(i) < 0).toBe(colour === skylight);
    });
  finish.dispose();
  Object.assign(globalThis, { Worker });
});

test("a low open terrace backs onto grass, and the main stand never does", () => {
  const small = ground(2500, { style: "heritage", corners: [false, false, false, false] }, [100, 0, 0, 0]);
  expect(paints(build(small))).toContain(bank);
  const open = ground(2500, { style: "heritage", corners: [false, false, false, false] }, [0, 100, 100, 100]);
  expect(paints(build(open))).not.toContain(bank);
  expect(paints(build(ground(32000)))).not.toContain(bank);
});

test("floodlight towers stand behind closed corners, and roof lamps hang on the roof edge", () => {
  const distance = ([x, , z]: number[]) => Math.hypot(Math.max(-x, x - L), Math.max(-z, z - W));
  const closed = masts(ground(32000), 32000, L, W),
    open = masts(ground(32000, { corners: [false, false, false, false] }), 32000, L, W),
    roof = masts(ground(32000, { towers: false }), 32000, L, W);
  for (let i = 0; i < 4; i++) {
    expect(distance(closed[i])).toBeGreaterThan(30);
    expect(distance(open[i])).toBeLessThan(14);
    expect(distance(roof[i])).toBeLessThan(14);
  }
});

test("a match loads maps only for the surfaces that its stands need", () => {
  const colours = (kinds?: Parameters<typeof palette>[2]) => {
    const p = palette({ maps: 0, anisotropy: 1, blend: false, rooms: false, near: 0 }, () => {}, { kinds }),
      shader = { uniforms: {} as Record<string, { value: never }>, vertexShader: "", fragmentShader: "" };
    p.box.onBeforeCompile(shader as never, null as never);
    const { coatColour, coatRepeat } = shader.uniforms as unknown as {
      coatColour: { value: T.DataArrayTexture };
      coatRepeat: { value: T.Vector4[] };
    };
    p.dispose();
    return { depth: coatColour.value.image.depth, slots: coatRepeat.value.map((v) => v.w) };
  };
  expect(colours()).toEqual({ depth: mapped.length, slots: surfaces.map((name) => mapped.indexOf(name as never)) });
  const few = colours(["brick", "steel"]);
  expect(few.depth).toBe(2);
  expect(few.slots[surfaces.indexOf("brick")]).toBe(0);
  expect(few.slots[surfaces.indexOf("steel")]).toBe(1);
  expect(few.slots[surfaces.indexOf("tile")]).toBe(-1);
  expect(layers.brick.repeat).toHaveLength(2);
});

test("seats are cut from the bank in the shader", () => {
  const shader = {
    uniforms: {},
    vertexShader: "#include <common>\n#include <begin_vertex>",
    fragmentShader: "#include <common>\n#include <color_fragment>",
  };
  seatMaterial().onBeforeCompile(shader as never, null as never);
  expect(shader.vertexShader).toContain("vSeat=");
  expect(shader.fragmentShader).toContain("fwidth(vSeat.x)");
});
