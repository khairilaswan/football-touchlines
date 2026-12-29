import { afterAll, beforeAll, expect, test } from "bun:test";
import * as T from "three";
import { budgets } from "../facilities/estate/budget";
import { palette } from "../facilities/estate/materials";
import { buildCity } from "./build";
import { model, planCity } from "./layout";
import type { CityView, HomeKind, Style, Venue } from "./types";

const { document } = globalThis;
beforeAll(() => {
  const pen = new Proxy({}, { get: () => () => ({}), set: () => true });
  globalThis.document = { createElement: () => ({ getContext: () => pen }) } as unknown as Document;
});
afterAll(() => void Object.assign(globalThis, { document }));

const venues: Venue[] = ["restaurant", "hotel", "estate_agent", "car_dealer", "pub"],
  styles: Style[] = ["british", "nordic", "continental", "mediterranean", "latin", "desert", "tropical", "modern"],
  homes: (HomeKind | null)[] = [null, "city_flat", "terrace", "detached", "villa"];

function cityOf(i: number) {
  const club = (id: number, mine: boolean) => ({ id, name: "Club " + id, stadium: "Park", capacity: 4000 + 17000 * (i % 4), primary: "#b3121d", secondary: "#ffffff", mine });
  return {
    seed: 1000 + i * 7919,
    size: (i * 37) % 101,
    economy: 60,
    style: styles[i % styles.length],
    clubs: [club(1, true), club(2, false)],
    car: i % 2 ? "Vantello GT" : null,
    home: { kind: homes[i % homes.length] },
    venues: venues.map((venue) => ({ venue, name: "The " + venue })),
  } as unknown as CityView;
}

test("every place, the home and the grounds stand in the model and can be chosen", () => {
  for (let i = 0; i < 16; i++) {
    const city = cityOf(i),
      plan = planCity(city),
      site = new T.Scene();
    const { targets, pins, trees } = buildCity(site, plan, city, palette(budgets.low, () => {}), budgets.low);
    const wanted = [...venues, "home", ...plan.grounds.map((g) => `club:${city.clubs[g.club].id}`)];
    expect([...pins.keys()].map(String).sort()).toEqual(wanted.sort());
    expect(new Set([...targets.values()].map(String))).toEqual(new Set(wanted));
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
