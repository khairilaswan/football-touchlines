import { test, expect } from "bun:test";
import { estatePlan, type Identity } from "./plan";
import type { FacilityKind, FacilitiesView } from "../types";

const kinds: FacilityKind[] = [
  "stadium",
  "pitch",
  "training_ground",
  "training_equipment",
  "medical_centre",
  "gym",
  "locker_room",
  "office",
  "canteen",
  "club_shop",
  "team_bus",
  "guest_house",
];
function view(level = 1) {
  return {
    club: "United",
    stadium: null,
    training_ground: "East Park",
    situations: [],
    facilities: kinds.map((kind) => ({ kind, level, condition: 80 })),
  } as FacilitiesView;
}

test("a legacy career without venue, statues or extra club data still has every address", () => {
  const save = view(0),
    before = JSON.stringify(save);
  const plan = estatePlan(save, null);
  expect(plan.lots.map((p) => p.row.kind)).toEqual(kinds);
  expect(plan.statues).toEqual([]);
  expect([plan.length, plan.width]).toEqual([105, 68]);
  expect(JSON.stringify(save)).toBe(before);
});
test("a club keeps its layout through construction, wear, upgrades and renaming", () => {
  const info = { id: 12 } as Identity;
  const coordinates = (v: FacilitiesView) =>
    estatePlan(v, info)
      .lots.map(({ row, x, z }) => [row.kind, x, z])
      .sort();
  const v = view(5);
  v.club = "Rovers";
  v.facilities.reverse();
  v.facilities[0].work = { kind: v.facilities[0].kind } as any;
  v.facilities[1].condition = 19;
  expect(coordinates(v)).toEqual(coordinates(view(0)));
  expect(estatePlan(v, info).lots[1].row.condition).toBe(19);
});
test("only the pitch is nested, even with the largest surface and alternate precincts", () => {
  const v = view();
  v.stadium = { pitch_length_m: 120, pitch_width_m: 90 } as any;
  const shapes = new Set<string>();
  for (let id = 1; id <= 40; id++) {
    const { lots } = estatePlan(v, { id } as Identity);
    shapes.add(JSON.stringify(lots.map((p) => p.x)));
    for (const [index, p] of lots.entries()) {
      expect(Math.abs(p.x) + p.width / 2).toBeLessThan(205);
      expect(Math.abs(p.z) + p.depth / 2).toBeLessThan(110);
      for (const q of lots.slice(index + 1)) {
        const overlap = Math.abs(p.x - q.x) < (q.width + p.width) / 2 && Math.abs(p.z - q.z) < (q.depth + p.depth) / 2;
        expect(overlap).toBe(p.row.kind === "stadium" && q.row.kind === "pitch");
      }
    }
  }
  expect(shapes.size).toBe(8);
});
test("kit, venue and issue badges follow the current club", () => {
  const v = view();
  v.stadium = { name: "City Oval", pitch_length_m: 100, pitch_width_m: 65, capacity: 4567 } as any;
  v.situations = [{ kind: "gym" }, { kind: "gym" }] as any;
  const p = estatePlan(v, { id: 4, kit: { primary: "#ffbbcc" } } as Identity);
  expect(p.primary).toBe("#ffbbcc");
  expect(p.ground?.capacity).toBe(4567);
  expect(p.lots[1].width).toBe(100);
  expect(p.lots.find((l) => l.row.kind === "gym")?.issues).toBe(2);
  expect(p.lots[0].issues).toBe(0);
});
