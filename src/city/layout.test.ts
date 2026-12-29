import { describe, expect, test } from "bun:test";
import { overlap, type Rect } from "../facilities/estate/layout";
import { model, planCity, riverAt, skyline, type Site } from "./layout";
import type { Style } from "./types";

const styles: Style[] = ["british", "nordic", "continental", "mediterranean", "latin", "desert", "tropical", "modern"];
const cities: Site[] = styles.flatMap((style, i) =>
  [0, 35, 70, 100].flatMap((size, k) =>
    [1, 2, 3].map((n) => ({ seed: 7919 * (i * 40 + k * 7 + n), size, economy: 40 + 15 * k, style })),
  ),
);
const inside = (a: Rect, b: Rect) =>
  Math.abs(a.x - b.x) * 2 + a.width <= b.width + 0.01 && Math.abs(a.z - b.z) * 2 + a.depth <= b.depth + 0.01;

describe("city plan", () => {
  test("is the same every time", () => {
    expect(planCity(cities[5])).toEqual(planCity(cities[5]));
    expect(planCity(cities[5]).buildings).not.toEqual(planCity({ ...cities[5], seed: 5 }).buildings);
  });

  test("keeps everything on its block and nothing on top of another", () => {
    for (const site of cities) {
      const plan = planCity(site),
        placed: [string, Rect][] = [
          ...Object.entries(plan.venues),
          ...plan.buildings.map((b) => [b.use, b] as [string, Rect]),
        ];
      const name = `${site.style} ${site.size} ${site.seed}`;
      for (const [what, rect] of placed) {
        expect(plan.blocks.some((b) => inside(rect, b)) ? "" : `${what} stands in the street (${name})`).toBe("");
        expect(Math.abs(rect.x) + rect.width / 2).toBeLessThan(385 / model);
        expect(Math.abs(rect.z) + rect.depth / 2).toBeLessThan(285 / model);
      }
      placed.forEach(([what, a], i) =>
        placed.slice(i + 1).forEach(([other, b]) => {
          if (overlap(a, { ...b, width: b.width - 0.02, depth: b.depth - 0.02 })) throw new Error(`${what} and ${other} overlap (${name})`);
        }),
      );
      for (const [i, a] of plan.blocks.entries()) for (const b of plan.blocks.slice(i + 1)) expect(overlap(a, b)).toBe(false);
      for (const road of [...plan.roads, ...plan.crossings])
        for (const block of plan.blocks)
          expect(overlap({ ...road, width: road.width - 0.02, depth: road.depth - 0.02 }, block)).toBe(false);
    }
  });

  test("gives every place a plot of its own near the middle, with nothing tall in front", () => {
    for (const site of cities) {
      const plan = planCity(site),
        places = Object.entries(plan.venues);
      expect(places.length).toBe(7);
      const plots = places.map(([, v]) => plan.blocks.findIndex((b) => inside(v, b)));
      expect(new Set(plots).size).toBe(places.length);
      for (const [what, v] of places) {
        expect(Math.hypot(v.x, v.z)).toBeLessThan(what === "golf_club" ? 440 : 330);
        const plot = plan.blocks[plots[places.findIndex(([name]) => name === what)]];
        expect(plan.buildings.some((b) => inside(b, plot))).toBe(false);
        for (const b of plan.buildings)
          if (b.z > v.z && b.z - v.z < 90 && Math.abs(b.x - v.x) < 10) expect(b.floors <= 3 ? "" : `${what} is hidden`).toBe("");
      }
    }
  });

  test("has suburbs around a large city and fields around a small one", () => {
    for (const site of cities) {
      const plan = planCity(site);
      if (site.size < 40) expect([plan.suburbs.length, plan.extent]).toEqual([0, plan.reach]);
      else expect(plan.suburbs.length).toBeGreaterThan(site.size);
      expect(plan.suburbs.length).toBeLessThan(900);
      for (const [i, s] of plan.suburbs.entries()) {
        for (const other of [...plan.blocks, ...plan.suburbs.slice(i + 1)]) if (overlap(s, other)) throw new Error("A suburb stands on something");
        if (plan.river) expect(Math.abs(s.z - riverAt(plan.river, s.x))).toBeGreaterThan(s.depth / 2 + plan.river.width / 2);
      }
    }
  });

  test("grows with people and money", () => {
    const at = (size: number, economy: number) => planCity({ ...cities[0], seed: 99, size, economy });
    const [small, large] = [at(5, 40), at(100, 95)];
    expect(large.buildings.length).toBeGreaterThan(small.buildings.length * 2);
    expect(large.top).toBeGreaterThan(small.top * 2);
    expect(skyline({ size: 5, economy: 40, style: "british" })).toBe(0);
    expect(large.buildings.length).toBeLessThan(1500);
  });
});
