import { expect, test } from "bun:test";
import { decks } from "../../screens/career/live/three/stands";
import { stadiumQuote, historicView, total, type Bowl, type Snapshot } from "./stadium";
import { walkingSpace, stops } from "./cameras";
import type { FacilitiesView } from "../types";
import type { Plan } from "./plan";
function ground(): Bowl {
  return {
    style: "heritage",
    corners: [false, false, false, false],
    screens: 1,
    towers: true,
    tunnel: true,
    dugouts: true,
    digital: false,
    sides: ["South", "East", "North", "West"].map((name) => ({
      name,
      capacity: 5001,
      cover: 50,
      tiers: 1,
      colour: "#112242",
      hospitality: false,
    })),
  };
}
test("stand quote mirrors the career cost and closes only structurally affected bays", () => {
  const a = ground(),
    b = ground();
  b.sides[1].cover = 100;
  b.sides[1].name = "The Railway End";
  expect(stadiumQuote(a, b, 400000, 50000)).toMatchObject({
    cost: 401000,
    days: 53,
    available: 17504,
    closed: [false, true, false, false],
  });
  const c = ground();
  c.sides[0].capacity -= 200;
  c.sides[0].tiers = 3;
  c.sides[0].hospitality = true;
  c.sides[0].name = "The Foundry";
  expect(stadiumQuote(a, c, 400000, 50000)).toMatchObject({ cost: 3771000, days: 124, capacity: 19804 });
  expect(stadiumQuote(a, a, 400000, 50000).cost).toBe(0);
});
test("cosmetic work leaves turnstiles open and bad layouts cannot be commissioned", () => {
  const a = ground(),
    b = ground();
  b.towers = false;
  b.digital = true;
  b.corners = [false, false, false, false];
  b.style = "arena";
  b.sides[0].colour = "#ff3333";
  expect(stadiumQuote(a, b, 400000, 50000)).toMatchObject({ available: total(a), cost: 1900000, days: 56 });
  b.sides[0].capacity = 20001;
  expect(stadiumQuote(a, b, 1, 100000).reason).toBeTruthy();
  b.sides[0].tiers = 2;
  expect(stadiumQuote(a, b, 1, 100000).reason).toBeFalsy();
  expect(stadiumQuote(a, b, 1, 22000).reason).toBeTruthy();
  b.sides[0].name = " ";
  expect(stadiumQuote(a, b, 1, 100000).reason).toBeTruthy();
});
test("all tier combinations stay inside the protected plot at maximum pitch dimensions", () => {
  for (const tiers of [1, 2, 3])
    for (const seats of [50, 3000, 20000 * tiers])
      for (const metres of [45, 90, 120]) {
        const levels = decks({ ...ground().sides[0], capacity: seats, tiers }, metres);
        expect(levels.length).toBe(tiers);
        for (const tier of levels) expect(tier.rows * 0.8 + tier.depth).toBeLessThanOrEqual(20.001);
      }
});
test("walking respects walls and guided stops prioritise projects on this site", () => {
  const plan = {
    frame: { x: 0, width: 300 },
    spread: { out: 1, x: 0, z: 0 },
    lots: [
      { x: 0, z: 0, turn: 1, width: 80, depth: 20, row: { kind: "gym", level: 1 } },
      { x: 50, z: 20, row: { kind: "pitch", level: 1 }, works: {} },
    ],
  } as Plan;
  expect(walkingSpace(plan, 0, 22)).toBe(false);
  expect(walkingSpace(plan, 22, 0)).toBe(true);
  expect(walkingSpace(plan, 160, 0)).toBe(false);
  expect(stops(plan)[0].row.kind).toBe("pitch");
  expect(plan.lots[0].row.kind).toBe("gym");
});
test("the history slider sources condition, venues and projects from the archived season", () => {
  const v = {
    estate: { unit: 100, matchday: true },
    stadium: { name: "New ground", capacity: 50000 },
    facilities: [{ kind: "gym", level: 5, condition: 90 }],
    statues: [{}],
  } as unknown as FacilitiesView;
  const frame = {
    date: "2024-07-01",
    stadium: "Old ground",
    capacity: 7500,
    items: [{ kind: "gym", level: 1, condition: 61.7 }],
    projects: [{ kind: "gym", action: "repair" }],
    statues: [],
  } as unknown as Snapshot;
  const history = historicView(v, frame);
  expect(history.facilities[0]).toMatchObject({ level: 1, condition: 62, work: { action: "repair" } });
  expect(history.stadium?.capacity).toBe(7500);
  expect(history.statues).toHaveLength(0);
  expect(v.stadium?.capacity).toBe(50000);
});
