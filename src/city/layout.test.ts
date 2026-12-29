import { describe, expect, test } from "bun:test";
import { overlap, type Rect } from "../facilities/estate/layout";
import { groundSize, model, mostGrounds, planCity, skyline, type Site } from "./layout";
import type { CityClub, Style } from "./types";

const club = (id: number, capacity: number, mine = false): CityClub => ({
  ...{ id, name: "Club " + id, short_name: "C" + id, stadium: "Ground " + id, capacity, mine },
  ...{ primary: "#aa2222", secondary: "#ffffff" },
});
const styles: Style[] = ["british", "nordic", "continental", "mediterranean", "latin", "desert", "tropical", "modern"];
const cities: Site[] = styles.flatMap((style, i) =>
  [0, 35, 70, 100].flatMap((size, k) =>
    [1, 2, 3].map((n) => ({
      ...{ seed: 7919 * (i * 40 + k * 7 + n), size, economy: 40 + 15 * k, style },
      clubs: Array.from({ length: k === 3 ? 19 : k + 1 }, (_, c) => club(c + 1, 61000 / (c + 1), c === n % (k + 1))),
    })),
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
          ...Object.entries(plan.homes),
          ...plan.grounds.map((g) => ["ground " + g.club, g] as [string, Rect]),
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

  test("always has a ground for the player's club, and a few for the others", () => {
    for (const site of cities) {
      const { grounds } = planCity(site);
      expect(site.clubs[grounds[0].club].mine).toBe(true);
      expect(grounds.length).toBeLessThanOrEqual(mostGrounds);
      expect(new Set(grounds.map((g) => g.club)).size).toBe(grounds.length);
    }
    expect(groundSize(60000).width).toBeGreaterThan(groundSize(5000).width);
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
