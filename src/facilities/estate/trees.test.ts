import { afterAll, beforeAll, expect, test } from "bun:test";
import * as T from "three";
import type { FacilitiesView } from "../types";
import { Structure } from "./architecture";
import { Breeze } from "./breeze";
import { budgets } from "./budget";
import { fieldAt } from "./field";
import { LawnMap, slabs } from "./grass";
import { landscape } from "./landscape";
import { clusters, middle, paintLeaves, solid } from "./leaves";
import { palette } from "./materials";
import { Parts } from "./parts";
import { estatePlan, type Identity } from "./plan";
import { nearest } from "./trees";
import { growth, growTree, sizeOf, species } from "./treeShapes";

const { document } = globalThis;
beforeAll(() => {
  const pen = new Proxy({}, { get: () => () => ({}), set: () => true });
  globalThis.document = { createElement: () => ({ getContext: () => pen }) } as unknown as Document;
});
afterAll(() => void Object.assign(globalThis, { document }));
const plain = () => palette(budgets.low, () => {});

test("every club keeps its trees where they stood as round balls", () => {
  const kinds = ["stadium", "pitch", "training_ground", "training_equipment", "medical_centre", "gym"];
  kinds.push("locker_room", "office", "canteen", "club_shop", "team_bus", "guest_house");
  const facilities = kinds.map((kind) => ({ kind, level: 1, condition: 80 }));
  const view = { club: "United", stadium: null, training_ground: "", situations: [], facilities } as unknown as FacilitiesView;
  // Count, and sums of x, z, r and x*z, taken from the last version with balls.
  const before: [number, "home" | "training", number, number[]][] = [
    [12, "home", 464, [933.071, 3895.491, 2022.252, -578714.509]],
    [13, "home", 461, [-3641.962, 3373.257, 1986.003, 465631.66]],
    [12, "training", 424, [-804.21, 504.933, 1921.559, -445033.026]],
    [13, "training", 424, [-952.623, -375.552, 1889.384, -463962.391]],
  ];
  for (const [id, site, count, sums] of before) {
    const plan = estatePlan(view, { id } as Identity, site),
      plant = () => landscape(new T.Scene(), plan, plain(), new Parts(new T.Scene()).group, () => {}),
      trees = plant();
    expect(plant()).toEqual(trees);
    // Trees of the country around are new and stand on the slopes.
    const old = trees.filter((tree) => tree.y === undefined);
    expect(old.length).toBe(count);
    const total = (of: (tree: (typeof old)[number]) => number) => old.reduce((sum, tree) => sum + of(tree), 0);
    [total((t) => t.x), total((t) => t.z), total((t) => t.r), total((t) => t.x * t.z)].forEach((sum, i) =>
      expect(Math.abs(sum - sums[i])).toBeLessThan(i === 3 ? 60 : 0.3),
    );
    for (const { x, y, z } of trees) if (y !== undefined) expect(Math.hypot(x, z)).toBeGreaterThan(400);
  }
});

test("the nearest trees are the full ones, and none loses its leaves in view", () => {
  const spots = Array.from({ length: 60 }, (_, i) => ({ x: i * 4, z: (i * 37) % 50 })),
    eye = new T.Vector3(100, 1.7, 20),
    far = (i: number, from = eye) => Math.hypot(spots[i].x - from.x, 4 - from.y, spots[i].z - from.z);
  const { order, full, from, to, step } = nearest(spots, eye, 12);
  expect(full).toBe(12);
  expect(order.map((i) => far(i))).toEqual(order.map((i) => far(i)).sort((a, b) => a - b));
  expect(from).toBeLessThan(to);
  // Until the trees are sorted again, the eye stays within `step`. The light ones must stay beyond `to`.
  for (const way of [-1, 1]) {
    const moved = eye.clone().setX(eye.x + way * step);
    for (const i of order.slice(full)) expect(far(i, moved)).toBeGreaterThanOrEqual(to - 1e-6);
  }
  expect(nearest(spots, eye, 0).full).toBe(0);
  // From high above no tree is near enough.
  expect(nearest(spots, new T.Vector3(100, 500, 20), 12).full).toBe(0);
});

test("a light tree is the first part of the full one, inside the same outline", () => {
  for (const kind of species) {
    const { leaves, far, wood } = growTree(kind, 0.18),
      { height, radius } = sizeOf(kind);
    const order = leaves.attributes.card;
    for (let i = 4; i < order.count; i += 4) expect(order.getW(i)).toBeGreaterThan(order.getW(i - 4));
    expect(far.index!.count).toBeLessThan(leaves.index!.count * 0.4);
    // At the distance of the change the shader has grown the kept cards around their pivots, and nothing else is left. That is the light tree.
    const { position: near } = leaves.attributes,
      grown = growth(0.18) - 1;
    for (let i = 0; i < order.count && order.getW(i) < 0.18; i++)
      for (let k = 0; k < 3; k++)
        expect(
          Math.abs(near.getComponent(i, k) + order.getComponent(i, k) * grown - far.attributes.position.getComponent(i, k)),
        ).toBeLessThan(1e-4);
    for (const { attributes } of [leaves, far, wood]) for (const v of attributes.position.array) expect(Number.isFinite(v)).toBe(true);
    leaves.computeBoundingBox();
    const { min, max } = leaves.boundingBox!;
    expect(max.y / height).toBeWithin(0.92, 1.1);
    expect(min.y).toBeGreaterThan(1.1);
    expect((max.x - min.x) / 2 / radius).toBeWithin(0.8, 1.45);
  }
});

test("leaf pictures keep their cover and their mean colour in every size", () => {
  const { width, height, levels } = paintLeaves(32);
  const cover = levels.map(({ colour }) => {
    let sum = 0;
    for (let i = 3; i < colour.length; i += 4) sum += +(colour[i] >= 128);
    return sum / (colour.length / 4);
  });
  for (const share of cover.slice(0, 4)) expect(Math.abs(share / cover[0] - 1)).toBeLessThan(0.12);
  const { colour } = levels[0];
  expect(width / 4).toBe(height / 2);
  for (const [k] of clusters.entries()) {
    let sum = 0,
      weight = 0;
    for (let y = 0; y < 32; y++)
      for (let x = 0; x < 32; x++) {
        const i = ((Math.floor(k / 4) * 32 + y) * width + (k % 4) * 32 + x) * 4;
        sum += new T.Color().setRGB(0, colour[i + 1] / 255, 0, T.SRGBColorSpace).g * colour[i + 3];
        weight += colour[i + 3];
      }
    expect(sum / weight / middle).toBeWithin(0.85, 1.15);
  }
  const [u, v] = solid;
  expect(colour[(Math.floor(v * height) * width + Math.floor(u * width)) * 4 + 3]).toBe(255);
});

test("grass grows on lawns, not on paths, pitches or under buildings", () => {
  const site = new T.Scene(),
    s = new Structure(plain(), 0.4);
  s.use("paving");
  s.box(3, 0.02, 0, 2, 0.1, 40, 0xffffff);
  s.use("lawn");
  s.box(-3, 0.05, 0, 2, 0.1, 40, 0x00ff00);
  s.box(0, 0.45, 4, 1, 0.9, 1, 0x00ff00); // a hedge
  s.use("render");
  s.box(0, 3, -5, 2, 6, 2, 0xffffff);
  s.box(0, 4, 0, 2, 0.2, 2, 0xffffff); // a canopy
  const pitch = new T.Mesh();
  pitch.userData.turf = [3, 3];
  pitch.rotation.x = -Math.PI / 2;
  pitch.position.set(6, 0.24, 0);
  s.root.add(pitch);
  s.finish(site);
  const map = new LawnMap();
  map.fill(0, 0, slabs(site));
  const at = (x: number, z: number) => {
    const k = Math.floor((z - map.corner.y) / LawnMap.cell) * LawnMap.size + Math.floor((x - map.corner.x) / LawnMap.cell);
    return Array.from(map.data.slice(k * 4, k * 4 + 4));
  };
  for (const [x, z] of [
    [3, 0],
    [0, 4],
    [0, -5],
    [6, 0],
  ])
    expect(at(x, z)[3]).toBe(-1);
  for (const [x, z] of [
    [0, 0],
    [1.5, 2],
    [6, 3],
  ])
    expect(at(x, z)[3]).toBe(0);
  const [r, g, b, a] = at(-3, 0);
  expect([r, g, b]).toEqual([0, 1, 0]);
  expect(a % 2).toBeCloseTo(0.1);
  expect(Math.floor(a / 2) / 50).toBeCloseTo(0.4);
});

test("the wind blows while somebody moves and then lets the view rest", () => {
  const breeze = new Breeze();
  expect(breeze.next(0.05)).toBe(false);
  breeze.stir();
  for (let t = 0; t < 1.9; t += 0.05) expect(breeze.next(0.05)).toBe(true);
  expect(breeze.strength).toBe(1);
  let frames = 0;
  while (breeze.next(0.05)) expect(++frames).toBeLessThan(70);
  expect(breeze.strength).toBe(0);
});

test("the country has fields of a sensible size, and a few woods", () => {
  let woods = 0,
    edge = 0;
  for (let i = 0; i < 4000; i++) {
    const { rim, wood } = fieldAt(400 + (i % 80) * 23, (i / 80) * 41);
    expect(rim).toBeWithin(0, 200);
    woods += +wood;
    edge += +(rim < 4);
  }
  expect(woods / 4000).toBeWithin(0.02, 0.25);
  expect(edge / 4000).toBeWithin(0.02, 0.25);
});
