import { afterAll, beforeAll, expect, test } from "bun:test";
import * as T from "three";
import { budgets } from "../facilities/estate/budget";
import { palette } from "../facilities/estate/materials";
import { buildCity } from "./build";
import { model, planCity } from "./layout";
import type { CityView, Style, Venue } from "./types";

const { document } = globalThis;
beforeAll(() => {
  const pen = new Proxy({}, { get: () => () => ({}), set: () => true });
  globalThis.document = { createElement: () => ({ getContext: () => pen }) } as unknown as Document;
});
afterAll(() => void Object.assign(globalThis, { document }));

const venues: Venue[] = ["restaurant", "hotel", "estate_agent", "car_dealer", "pub", "hospital", "golf_club"],
  styles: Style[] = ["british", "nordic", "continental", "mediterranean", "latin", "desert", "tropical", "modern"];

function cityOf(i: number) {
  return {
    seed: 1000 + i * 7919,
    size: (i * 37) % 101,
    economy: 60,
    style: styles[i % styles.length],
    venues: venues.map((venue) => ({ venue, title: "The " + venue })),
  } as unknown as CityView;
}

test("every place stands in the model and can be chosen", () => {
  for (let i = 0; i < 16; i++) {
    const city = cityOf(i),
      plan = planCity(city),
      site = new T.Scene();
    const { targets, pins, trees } = buildCity(site, plan, city, palette(budgets.low, () => {}), budgets.low);
    expect([...pins.keys()].sort()).toEqual([...venues].sort());
    expect(new Set(targets.values())).toEqual(new Set(venues));
    for (const pin of pins.values()) {
      expect(pin.y).toBeGreaterThan(2);
      expect(Math.abs(pin.x)).toBeLessThanOrEqual(plan.reach.x * model);
    }
    // Nothing is lost or thrown far away by a wrong number.
    site.traverse((o) => {
      if (!(o instanceof T.Mesh)) return;
      const { min, max } = new T.Box3().setFromObject(o);
      expect(Number.isFinite(min.x + min.y + min.z + max.x + max.y + max.z)).toBe(true);
    });
    for (const { x, z, r } of trees) expect(Number.isFinite(x + z + r) && r > 0).toBe(true);
    expect(trees.length).toBeLessThan(2600);
  }
});

test("the same city looks the same every time", () => {
  const picture = () => {
    const city = cityOf(3),
      site = new T.Scene(),
      seen: number[] = [];
    const { trees } = buildCity(site, planCity(city), city, palette(budgets.low, () => {}), budgets.low);
    site.traverse((o) => o instanceof T.InstancedMesh && seen.push(o.count, ...o.instanceMatrix.array.slice(0, 160)));
    return JSON.stringify([seen, trees]);
  };
  expect(picture()).toBe(picture());
});
