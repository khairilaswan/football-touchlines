import { afterAll, beforeAll, expect, test } from "bun:test";
import * as T from "three";
import type { FacilitiesView, FacilityKind } from "../types";
import { flock, nearby, Structure } from "./architecture";
import { budgets } from "./budget";
import { asset } from "./buildings";
import { landscape } from "./landscape";
import { coat, palette } from "./materials";
import { peopleOf } from "./people";
import { Parts } from "./parts";
import { estatePlan, type Identity } from "./plan";
import { forecourt, free, kerbside, lanesOf, roadsOf, streets } from "./streets";
import { carAt } from "./vehicles";

const { document } = globalThis;
beforeAll(() => {
  const pen = new Proxy({}, { get: () => () => ({}), set: () => true });
  globalThis.document = { createElement: () => ({ getContext: () => pen }) } as unknown as Document;
});
afterAll(() => void Object.assign(globalThis, { document }));

const kinds = ["stadium", "pitch", "training_ground", "training_equipment", "medical_centre", "gym"];
kinds.push("locker_room", "office", "canteen", "club_shop", "team_bus", "guest_house");
function planOf(id: number, level = 1, site: "home" | "training" = "home") {
  const facilities = kinds.map((kind) => ({ kind, name: kind, level, condition: 80 }));
  const view = { club: "United", stadium: null, training_ground: "", situations: [], facilities } as unknown as FacilitiesView;
  return estatePlan(view, { id } as Identity, site);
}

// Greatest height at levels 1 to 5, and how far the front may leave the plot.
// Both come from the plain boxes of the first version. The pins stand on the highest point,
// and nobody sees them move by a few centimetres.
const before: [FacilityKind, number[], number[]][] = [
  ["office", [5.381, 9.881, 10.08, 15.12, 15.12], [0, 0, 0, 0, 0.53]],
  ["gym", [7.539, 8.21, 8.88, 9.551, 10.222], [0, 0, 0, 0, 0.02]],
  ["medical_centre", [5.381, 5.381, 5.381, 9.951, 9.972], [0, 0, 0, 0, 0.02]],
  ["canteen", [5.381, 5.381, 5.381, 5.407, 5.424], [0, 0, 0.58, 1.38, 2.18]],
  ["guest_house", [6.877, 11.574, 11.771, 16.468, 16.665], [0, 0, 0, 0, 0.27]],
  ["club_shop", [6.481, 6.481, 6.481, 6.485, 6.5], [0, 0, 0, 0.45, 1.16]],
  ["locker_room", [6.43, 6.578, 6.726, 6.873, 7.021], [0, 0, 0, 0.61, 1.29]],
  ["team_bus", [3.15, 3.46, 3.77, 4.08, 4.39], [0, 0, 0, 0, 0]],
  ["training_equipment", [3.17, 3.17, 3.17, 3.17, 3.17], [0, 0, 0, 0, 0]],
];
const eachBuilding = (check: (root: T.Group, kind: FacilityKind, level: number) => void, budget = budgets.high) => {
  for (const [kind] of before)
    for (let level = 1; level <= 5; level++) {
      const plan = planOf(12, level),
        s = new Structure(palette(budget, () => {}));
      asset(s, plan.lots.find((p) => p.row.kind === kind)!, plan);
      s.finish(new T.Scene());
      s.root.updateMatrixWorld(true);
      check(s.root, kind, level);
    }
};

test("buildings keep their height, and stay on their plots as far as they did", () => {
  for (const budget of [budgets.low, budgets.high])
    eachBuilding((root, kind, level) => {
      const [, heights, front] = before.find(([k]) => k === kind)!,
        { min, max } = new T.Box3().setFromObject(root),
        { width, depth } = planOf(12, level).lots.find((p) => p.row.kind === kind)!,
        label = `${kind} ${level}`;
      expect([label, Math.abs(max.y - heights[level - 1]) < 0.1]).toEqual([label, true]);
      const out = [-min.x - width / 2, max.x - width / 2, -min.z - depth / 2, max.z - depth / 2 - front[level - 1]];
      expect([label, out.map((v) => +Math.max(0, v - 0.01).toFixed(2))]).toEqual([label, [0, 0, 0, 0]]);
    }, budget);
});

test("nothing covers the name of a building", () => {
  eachBuilding((root, kind, level) => {
    root.traverse((sign) => {
      if (!(sign instanceof T.Mesh) || !(sign.geometry instanceof T.PlaneGeometry)) return;
      const { width, height } = sign.geometry.parameters,
        out = new T.Vector3(0, 0, 1).transformDirection(sign.matrixWorld);
      for (const [u, v] of [
        [0, 0],
        [-0.47, 0.4],
        [0.47, 0.4],
        [-0.47, -0.4],
        [0.47, -0.4],
      ])
        for (const rise of [0, 0.6, 1.1]) {
          const at = new T.Vector3(u * width, v * height, 0).applyMatrix4(sign.matrixWorld),
            way = out.clone().setY(rise).normalize();
          const hits = new T.Raycaster(at.addScaledVector(way, 0.02), way, 0, 9).intersectObject(root, true);
          expect([kind, level, u, v, rise, hits.length]).toEqual([kind, level, u, v, rise, 0]);
        }
    });
  });
});

test("the same club always has the same people and cars, on the ground and in their places", () => {
  for (const id of [12, 13]) {
    const plan = planOf(id),
      { visitors, players } = peopleOf(plan, 2, forecourt);
    expect(peopleOf(planOf(id), 2, forecourt)).toEqual({ visitors, players });
    expect([visitors.length, players.length]).toEqual([8, 10]);
    const { x, z } = plan.lots.find((p) => p.row.kind === "stadium")!;
    for (const p of visitors) expect([Math.abs(p.x - x) <= 60, p.z >= z + 72 && p.z <= z + 77, p.y]).toEqual([true, true, forecourt]);
    // Better quality adds people and leaves the others where they are.
    const spot = ({ x, z }: { x: number; z: number }) => [x, z];
    expect(peopleOf(plan, 3, forecourt).visitors.slice(0, 8).map(spot)).toEqual(visitors.map(spot));

    expect(kerbside(plan)).toEqual(kerbside(planOf(id)));
    expect(carAt(plan, 16.5, 0, 67, 2)).toEqual(carAt(plan, 16.5, 0, 67, 2));
    for (let i = 0; i < 16; i++) {
      const car = carAt(plan, 16.5 + i * 3, 0, 67, 1);
      expect(Math.hypot(car.x - 16.5 - i * 3, car.z - 67)).toBeLessThan(0.3);
    }
  }
});

test("asphalt covers every road once, also where roads meet", () => {
  for (const site of ["home", "training"] as const) {
    const plan = planOf(12, 1, site),
      s = new Structure(palette(budgets.low, () => {})),
      { box, use } = s,
      laid: number[][] = [];
    let surface = "";
    Object.assign(s, {
      use: (...[name]: Parameters<typeof use>) => use((surface = name)),
      box: (...part: Parameters<typeof box>) => {
        const [x, , z, width, , depth] = part;
        if (surface === "asphalt") laid.push([x - width / 2, x + width / 2, z - depth / 2, z + depth / 2]);
        box(...part);
      },
    });
    streets(s, plan);
    for (const { axis, at, from, to, half } of roadsOf(plan))
      for (let u = from + 0.37; u < to; u += 0.71)
        for (const v of [at - half + 0.2, at + 0.2, at + half - 0.2]) {
          const [x, z] = axis === "x" ? [u, v] : [v, u];
          const over = laid.filter(([a, b, c, d]) => x > a && x < b && z > c && z < d).length;
          expect([site, axis, at, u, over]).toEqual([site, axis, at, u, 1]);
        }
  }
});

test("pavements stop at the roads that cross them, and every road leads somewhere", () => {
  for (const site of ["home", "training"] as const)
    for (const id of [12, 13]) {
      const plan = planOf(id, 1, site),
        roads = roadsOf(plan);
      for (const road of roads)
        for (const e of road.walk ? [-1, 1] : []) {
          const beside = road.at + e * (road.half + road.walk / 2);
          for (const [from, to] of free(
            road,
            roads.filter((o) => o !== road),
            beside - road.at,
          ))
            for (const o of roads)
              if (o.axis !== road.axis && beside > o.from && beside < o.to)
                expect(from >= o.at + o.half - 0.01 || to <= o.at - o.half + 0.01).toBe(true);
        }
      const trees = landscape(
          new T.Scene(),
          plan,
          palette(budgets.low, () => {}),
          new Parts(new T.Scene()).group,
          () => {},
        ).filter(({ y }) => y === undefined),
        lanes = lanesOf(plan, trees);
      for (const road of roads)
        for (const end of [road.from, road.to]) {
          const [x, z] = road.axis === "x" ? [end, road.at] : [road.at, end],
            meets = roads.some((o) => {
              const [along, across] = o.axis === "x" ? [x, z] : [z, x];
              return (
                o !== road &&
                o.axis !== road.axis &&
                Math.abs(across - o.at) <= o.half + 0.6 &&
                along >= o.from - 0.6 &&
                along <= o.to + 0.6
              );
            }),
            runsOn = lanes.some(([start]) => Math.hypot(start.x - x, start.y - z) < 1);
          expect([site, road.axis, road.at, end, meets || runsOn]).toEqual([site, road.axis, road.at, end, true]);
        }
      // A lane goes far into the country and misses the trees.
      for (const lane of lanes) {
        expect(lane[lane.length - 1].length()).toBeGreaterThan(800);
        expect(trees.filter((t) => lane.some((p) => Math.hypot(p.x - t.x, p.y - t.z) < 4)).length).toBe(0);
      }
    }
});

test("the ground is flat under all roads of the estate", () => {
  const scene = new T.Scene(),
    plan = planOf(12);
  landscape(
    scene,
    plan,
    palette(budgets.low, () => {}),
    new Parts(scene).group,
    () => {},
  );
  const land = scene.children.find(
    (o): o is T.Mesh => o instanceof T.Mesh && !(o instanceof T.InstancedMesh) && o.geometry.attributes.position.count === 101 * 101,
  )!;
  const { position } = land.geometry.attributes;
  for (const { axis, at, from, to, half } of roadsOf(plan))
    for (let i = 0; i < position.count; i++) {
      const [along, across] = axis === "x" ? [position.getX(i), position.getZ(i)] : [position.getZ(i), position.getX(i)];
      // One cell of the grid around the road counts as well.
      if (along > from - 18 && along < to + 18 && Math.abs(across - at) < half + 18) expect(position.getY(i)).toBe(0);
    }
});

test("each of many like things is drawn once, in the shape for its distance", () => {
  const site = new T.Scene(),
    colours = palette(budgets.high, () => {}),
    shape = (triangles: number) => coat(new T.PlaneGeometry(1, 1, triangles / 2), "paint", 0xffffff);
  const members = [0, 30, 300].map((x) => ({ x, z: 0, light: shape(8), plain: shape(2) }));
  let near: number[] = [];
  flock(site, colours, members, 10, (next) => (near = next));
  const mesh = site.children[0] as T.Mesh,
    { follow } = nearby(site),
    drawn = (x: number) => {
      follow(new T.Vector3(x, 1.7, 0));
      return [near, mesh.geometry.drawRange.count / 3];
    };
  expect(drawn(0)).toEqual([[0], 8 + 2]);
  expect(drawn(30)).toEqual([[1], 8 + 2]);
  expect(drawn(900)).toEqual([[], 3 * 2]);
  expect(drawn(15)).toEqual([[], 8 + 8 + 2]);
});
