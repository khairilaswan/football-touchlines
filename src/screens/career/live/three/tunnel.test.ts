import { afterAll, beforeAll, expect, test } from "bun:test";
import * as T from "three";
import type { Bowl, Stand } from "../../../../facilities/estate/stadium";
import { presets } from "./quality";
import { buildStands } from "./stands";
import { ARCH, carve, FRONT, HALF, modelTunnel, tunnelMouth, type Exit } from "./tunnel";
import { PACE, placeOut } from "./walkout";

const { document } = globalThis;
beforeAll(() => {
  // Signs draw on a canvas. Their pixels do not matter here.
  const pen = new Proxy({}, { get: () => () => ({ addColorStop() {} }), set: () => true });
  globalThis.document = { createElement: () => ({ getContext: () => pen }) } as unknown as Document;
});
afterAll(() => {
  Object.assign(globalThis, { document });
});

const club = (id: number, name: string, colour: string) => ({ club_id: id, name, short_name: name, kit_primary: colour, kit_secondary: "#ffffff" });
const home = club(7, "Home", "#8c1d2f"),
  away = club(8, "Away", "#1d4fa8");
function ground(capacity: number, change: Partial<Bowl> = {}): Bowl {
  const side = (share: number): Stand => {
    const seats = Math.floor(capacity * share);
    return { name: "Stand", capacity: seats, tiers: seats > 20000 ? 3 : seats > 5000 ? 2 : 1, cover: 100, colour: "#8c1d2f", hospitality: false };
  };
  return {
    sides: [0.35, 0.2, 0.25, 0.2].map(side),
    style: "contemporary",
    corners: [true, true, true, true],
    screens: 1,
    towers: true,
    tunnel: true,
    dugouts: true,
    digital: true,
    ...change,
  };
}
function build(capacity: number, design: Bowl | undefined, L: number, W: number, budget = presets.high) {
  const scene = new T.Scene();
  const venue = {
    home,
    away,
    stadium: "Ground",
    attendance: 0,
    away_attendance: 0,
    visuals: { capacity, covered_pct: 100, bowl: design && { design, closed: [false, false, false, false] } },
  };
  const { exit } = buildStands(scene, venue as Parameters<typeof buildStands>[1], L, W, false, null, budget, undefined);
  scene.updateMatrixWorld(true);
  return { scene, exit };
}

const PERSON = { radius: 0.32, tall: 2.05 };
interface Solid {
  name: string;
  box: T.Box3;
  place: T.Matrix4;
  corners: T.Vector3[];
}
/** Everything solid near the way out, with its triangles. */
function solids(scene: T.Scene, near: T.Box3) {
  const found: Solid[] = [];
  const place = new T.Matrix4(),
    box = new T.Box3();
  scene.traverse((part) => {
    if (!(part instanceof T.Mesh)) return;
    const geometry: T.BufferGeometry = part.geometry;
    geometry.computeBoundingBox();
    let corners: T.Vector3[] | undefined;
    for (let i = 0; i < (part instanceof T.InstancedMesh ? part.count : 1); i++) {
      if (part instanceof T.InstancedMesh) {
        part.getMatrixAt(i, place);
        place.premultiply(part.matrixWorld);
      } else place.copy(part.matrixWorld);
      if (!box.copy(geometry.boundingBox!).applyMatrix4(place).intersectsBox(near)) continue;
      const point = geometry.attributes.position,
        index = geometry.index;
      corners ??= Array.from({ length: index?.count ?? point.count }, (_, n) => new T.Vector3().fromBufferAttribute(point, index ? index.getX(n) : n));
      found.push({ name: `${geometry.type} ${i}`, box: box.clone(), place: place.clone(), corners });
    }
  });
  return found;
}
/** What somebody would bump into on this spot, from the ankle to the top of the head. */
function inTheWay(parts: Solid[], x: number, z: number) {
  const around = new T.Box3(new T.Vector3(x - PERSON.radius, 0.25, z - PERSON.radius), new T.Vector3(x + PERSON.radius, PERSON.tall, z + PERSON.radius));
  const ray = new T.Ray(),
    hit = new T.Vector3();
  return parts.flatMap(({ name, box, place, corners }) => {
    if (!box.intersectsBox(around)) return [];
    const back = place.clone().invert();
    // Through the shoulders both ways, at each height, against the triangles themselves.
    for (const y of [0.35, 0.9, 1.5, PERSON.tall])
      for (const [dx, dz] of [[1, 0], [0, 1]]) {
        const from = new T.Vector3(x - dx * PERSON.radius, y, z - dz * PERSON.radius);
        ray.set(from, new T.Vector3(dx, 0, dz)).applyMatrix4(back);
        for (let k = 0; k < corners.length; k += 3)
          if (ray.intersectTriangle(corners[k], corners[k + 1], corners[k + 2], false, hit) && hit.applyMatrix4(place).distanceTo(from) <= 2 * PERSON.radius)
            return [`${name} at ${hit.toArray().map((v) => v.toFixed(2)).join(", ")}`];
      }
    return [];
  });
}
/** Both files of players, every half metre from the door in the stand to the grass. */
function walk(scene: T.Scene, exit: Exit, L: number, W: number) {
  const parts = solids(scene, new T.Box3(new T.Vector3(L / 2 - 3, 0.2, W - 4), new T.Vector3(L / 2 + 3, PERSON.tall, W + exit.door)));
  const found: string[] = [];
  for (const side of [-1, 1])
    for (let s = -(exit.door - exit.arch) + 0.8; s < exit.arch + 3; s += 0.5) {
      const spot = placeOut(s, side, L, W + exit.arch);
      found.push(...inTheWay(parts, spot.x, spot.z).map((what) => `${s.toFixed(1)} m: ${what}`));
    }
  return found;
}

test("nothing stands in the way of the players as they walk out, at any ground", () => {
  for (const [L, W, capacities] of [
    [105, 68, [600, 3500, 15000, 32000, 60000, 90000]],
    [90, 45, [600, 32000]],
    [100, 64, [3500, 60000]],
    [120, 90, [15000, 90000]],
  ] as const)
    for (const capacity of capacities) {
      const { scene, exit } = build(capacity, ground(capacity, capacity < 5000 ? { style: "heritage" } : {}), L, W);
      expect(walk(scene, exit, L, W)).toEqual([]);
    }
  // Without a covered tunnel, without a stadium design, and with everything turned down.
  for (const [design, budget] of [
    [ground(20000, { tunnel: false }), presets.high],
    [undefined, presets.high],
    [undefined, presets.low],
    [ground(45000), presets.low],
    [ground(45000), presets.ultra],
  ] as const) {
    const { scene, exit } = build(20000, design, 105, 68, budget);
    expect(walk(scene, exit, 105, 68)).toEqual([]);
  }
});

test("the check itself sees a board across the tunnel, and the stand beside it", () => {
  const { scene, exit } = build(32000, ground(32000), 105, 68);
  // Six metres to the side there is a front wall.
  const beside = new T.Vector3(105 / 2 + 6, 1, 68 + FRONT - 0.7);
  expect(inTheWay(solids(scene, new T.Box3().setFromCenterAndSize(beside, new T.Vector3(1, 2, 1))), beside.x, beside.z)).not.toEqual([]);
  const board = new T.Mesh(new T.BoxGeometry(6, 1, 0.2));
  board.position.set(105 / 2, 0.5, 68 + 5.5);
  scene.add(board);
  scene.updateMatrixWorld(true);
  expect(walk(scene, exit, 105, 68)).not.toEqual([]);
});

test("the door is far enough back for a whole team to come out of the dark", () => {
  for (const capacity of [600, 15000, 60000]) {
    const { exit } = build(capacity, ground(capacity), 105, 68);
    expect(exit.arch).toBeCloseTo(FRONT + ARCH, 5);
    expect(exit.door).toBeGreaterThan(exit.arch + 4);
  }
  // Two people fit side by side.
  expect(Math.abs(placeOut(-3, 1, 105, 73).x - placeOut(-3, -1, 105, 73).x)).toBeGreaterThan(2 * PERSON.radius);
  expect(PACE).toBeGreaterThan(1);
});

test("the opening takes a clean piece out of rows, walls and boards", () => {
  const mouth = tunnelMouth({ rows: 26, base: 1.2, rise: 0.4 });
  // Rows make way until the next one clears a head and a ceiling.
  expect(1.2 + mouth.open * 0.4 - 0.48).toBeGreaterThan(3);
  expect(mouth.end).toBeGreaterThan(mouth.front);
  // A row that crosses the opening is left on both sides of it, and the area adds up.
  const [left, right, ...rest] = carve(mouth, 0, 1, 1, 10, 1);
  expect(rest).toEqual([]);
  expect(left.u).toBeCloseTo(-right.u, 6);
  expect(left.u + left.w / 2).toBeLessThan(-HALF);
  // Far from the opening, or above it, a box stays whole.
  expect(carve(mouth, 9, 1, 1, 4, 1)).toEqual([{ u: 9, y: 1, w: 4, h: 1 }]);
  expect(carve(mouth, 0, 9, 1, 10, 1)).toHaveLength(1);
  // A tall wall over the back of the tunnel keeps its upper part.
  const over = carve(mouth, 0, 3, mouth.front + 0.5, 10, 6);
  expect(over).toHaveLength(3);
  expect(over[2].y - over[2].h / 2).toBeCloseTo(2.95, 5);
  // A low terrace opens to the wall behind it.
  expect(tunnelMouth({ rows: 4, base: 0.6, rise: 0.3 }).open).toBe(4);
});

test("an uploaded stadium gets an opening where its own wall stands", () => {
  const L = 105,
    W = 68,
    scene = new T.Scene(),
    root = new T.Group();
  const paint = new T.MeshStandardMaterial(),
    far = new T.MeshStandardMaterial();
  const wall = new T.Mesh(new T.BoxGeometry(60, 1.2, 0.3), paint);
  wall.position.set(L / 2, 0.6, W + 6);
  // Rows that climb over the way out.
  const rows = new T.Mesh(new T.BoxGeometry(60, 0.3, 14), paint);
  rows.position.set(L / 2, 3.4, W + 14);
  rows.rotation.x = -0.4;
  const canopy = new T.Mesh(new T.BoxGeometry(3, 2.4, 3), paint);
  canopy.position.set(L / 2, 1.2, W + 4);
  const other = new T.Mesh(new T.BoxGeometry(60, 1.2, 0.3), far);
  other.position.set(L / 2, 0.6, -6);
  root.add(wall, rows, canopy, other);
  scene.add(root);
  const { exit, inside } = modelTunnel(scene, root, L, W, { name: "Home", colours: ["#8c1d2f", "#ffffff"] }, 2, false);
  // The arch stands just in front of the wall, and the door well behind it.
  expect(exit.arch).toBeGreaterThan(2.3);
  expect(exit.arch).toBeLessThanOrEqual(FRONT + ARCH);
  expect(exit.door).toBeGreaterThan(exit.arch + 4);
  // The stand is drawn with a gap, a canopy of its own is put away, and the far side is left alone.
  const shader = { uniforms: {} as Record<string, unknown>, vertexShader: T.ShaderLib.standard.vertexShader, fragmentShader: T.ShaderLib.standard.fragmentShader };
  (paint.onBeforeCompile as (s: typeof shader) => void)(shader);
  expect(shader.fragmentShader).toContain("discard;\n");
  expect(shader.fragmentShader.indexOf("wayOut.y")).toBeGreaterThan(0);
  expect(shader.vertexShader).toContain("vOut=(modelMatrix");
  expect(shader.uniforms.wayOut).toBeDefined();
  expect(canopy.visible).toBe(false);
  expect(wall.visible && rows.visible && other.visible).toBe(true);
  expect(Object.hasOwn(far, "onBeforeCompile")).toBe(false);
  // Nobody sits in the tunnel, and everybody else keeps their seat.
  expect(inside(L / 2, W + 7)).toBe(true);
  expect(inside(L / 2 + 4, W + 7)).toBe(false);
  expect(inside(L / 2, -7)).toBe(false);
  // What was added leaves the way free as well.
  scene.remove(root);
  scene.updateMatrixWorld(true);
  expect(walk(scene, exit, L, W)).toEqual([]);
});
