import { expect, test } from "bun:test";
import { blocked, edit, estimate, parcels, progress, type Estate, type Layout, type Pose, type Tool } from "./layout";
import { estatePlan } from "./plan";
import type { FacilitiesView, FacilityRow } from "../types";

const home = (x: number, z: number, turn = 0): Pose => ({ x, z, turn, site: "home" });
const gym: Tool = { kind: "move", facility: "gym" };
const road: Tool = { kind: "place", feature: "road", length: 30 };
const rows = [
  { kind: "gym", level: 2, building: true },
  { kind: "office", level: 1, building: true },
] as FacilityRow[];
function fixture() {
  return {
    club_id: 7,
    today: "2026-07-08",
    state: { layout: { items: [], land: [], placements: { gym: home(-30, 0), office: home(30, 0) } }, works: null, revision: 0 },
    rules: {
      home: { x: 0, z: 0, width: 200, depth: 160 },
      annex: { west: { x: -155, z: 0, width: 80, depth: 120 }, training: { x: 0, z: 0, width: 180, depth: 100 } },
      reserved: [{ x: 0, z: 0, width: 12, depth: 160 }],
      lots: { gym: { width: 40, depth: 20 }, office: { width: 30, depth: 25 } },
      features: { road: [8, 25], power: [1, 10], path: [3, 10], hedge: [2, 2] },
      moves: { gym: 5000, office: 10000 },
      removal: 50,
      limit: 128,
      prices: { training: 100000 },
    },
  } as unknown as Estate;
}

test("rotated footprints fit at the boundary without crossing reserved space or a neighbour", () => {
  const e = fixture(),
    l = e.state.layout;
  for (const p of [home(-85, 0), home(70, 0, 4), home(10, 0), home(45, 0), home(-155, 0), home(1.5, 0)]) expect(edit(e, l, gym, p)).toBe(l);
  const next = edit(e, l, gym, home(-85, 0, 1));
  expect(next.placements.gym).toEqual(home(-85, 0, 1));
  expect(l.placements.gym).toEqual(home(-30, 0));
  expect(parcels(e, { ...l, land: ["training", "west"] }, "home")).toEqual([e.rules.home, e.rules.annex.west]);
});

test("site transfers require land, include both costs and keep the original when undone", () => {
  const e = fixture(),
    l = e.state.layout;
  const destination: Pose = { ...home(30, 0, 1), site: "training" };
  expect(edit(e, l, gym, destination)).toBe(l);
  const next = edit(e, { ...l, land: ["training"] }, gym, destination);
  const built = edit(e, next, road, home(60, 60));
  expect(estimate(e, built, rows)).toMatchObject({ moves: ["gym"], land: ["training"], cost: 105750, days: 28 });
  expect(estimate(e, l, rows).cost).toBe(0);
  expect(estimate(e, built, []).days).toBe(14);
});

test("allow crossings but block duplicates, surface conflicts, unsupported lengths and excess items", () => {
  const e = fixture(),
    p = home(-50, 45);
  const l = edit(e, e.state.layout, road, p);
  expect(l.items).toHaveLength(1);
  expect(edit(e, l, road, p)).toBe(l);
  expect(blocked(e, l, { ...road, feature: "power" }, p)).toBeNull();
  expect(blocked(e, l, { ...road, feature: "path" }, { ...p, turn: 1 })).toBeNull();
  expect(blocked(e, l, { ...road, feature: "hedge" }, p)).toBeTruthy();
  expect(blocked(e, l, gym, p)).toBeTruthy();
  for (const length of [0, 7, 105]) expect(blocked(e, l, { ...road, length }, home(-45, 60))).toBeTruthy();
  e.rules.limit = 1;
  expect(blocked(e, l, road, home(-50, 60))).toBeTruthy();
  const cleared: Layout = { ...l, items: [] };
  e.state.layout = l;
  expect(estimate(e, cleared, rows)).toMatchObject({ cost: 50, days: 2 });
});

test("handover preview moves a single facility, shows dated works, and leaves the live map intact", () => {
  const e = fixture(),
    l = e.state.layout;
  const layout = edit(e, { ...l, land: ["training"] }, gym, { ...home(0, 0, 1), site: "training" });
  const works = { layout, cost: 105000, started: "2026-07-01", done: "2026-07-29" };
  e.state.works = works;
  const view = { estate: e, facilities: rows, situations: [{ kind: "gym" }] } as unknown as FacilitiesView;
  expect(estatePlan(view, null).lots).toHaveLength(2);
  expect(estatePlan(view, null, "home", layout).lots.map((p) => p.row.kind)).toEqual(["office"]);
  expect(estatePlan(view, null, "training", layout).lots).toMatchObject([
    { turn: 1, width: 40, depth: 20, issues: 1, works: { label: "Relocation", progress: 0.25 } },
  ]);
  expect(progress("2026-06-03", works)).toBe(0);
  expect(progress("2026-08-01", works)).toBe(1);
});
