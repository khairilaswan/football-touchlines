import { describe, expect, test } from "bun:test";
import { cloths, everyPlan, firstLook, fits, footprint, kindOf, kinds, place, settle, tidy, type KindId } from "./looks";
import { overlap, roomAt, solids, stretches, ways } from "./plans";
import { planCity, storey } from "../city/layout";
import { pushed, turned } from "./edits";
import { outlook } from "./outside";
import type { Piece } from "./types";
import { free as open, lookout, obstacles } from "./walk";

const free = (kind: KindId, x: number, z: number, turn = 0): Piece => ({ id: 99, kind, x, z, turn, tint: 0, tone: 0 });

for (const plan of everyPlan)
  describe(plan.id, () => {
    const look = firstLook(plan);

    test("every piece of the first day stands well", () => {
      expect(look.pieces.filter((p) => !fits(plan, p, look.pieces))).toEqual([]);
      expect(tidy(plan, look)).toEqual(look);
    });

    test("every wall belongs to a room, and every room is closed", () => {
      for (const room of plan.rooms)
        for (const side of ["n", "e", "s", "w"]) {
          const long = side === "n" || side === "s" ? room.x[1] - room.x[0] : room.z[1] - room.z[0],
            seen = stretches(plan).filter((s) => s.room === room && s.side === side);
          expect(seen.reduce((n, s) => n + s.span[1] - s.span[0], 0)).toBeCloseTo(long, 1);
        }
    });

    test("somebody who comes in can walk to every room", () => {
      const step = 0.1,
        blocks = [...solids(plan), ...look.pieces.filter((p) => kindOf(p.kind)!.layer === "floor").map(footprint)],
        open = (x: number, z: number) =>
          Math.abs(x) < plan.half.x - 0.22 && Math.abs(z) < plan.half.z - 0.22 && !blocks.some((b) => overlap(b, { x, z, width: 0.44, depth: 0.44, yaw: 0 }));
      expect(open(plan.start.x, plan.start.z)).toBe(true);
      const seen = new Set<string>(),
        rooms = new Set<string>(),
        queue = [[0, 0]];
      for (let at = queue.pop(); at; at = queue.pop()) {
        const [i, j] = at,
          [x, z] = [plan.start.x + i * step, plan.start.z + j * step],
          key = i + "," + j;
        if (seen.has(key) || !open(x, z)) continue;
        seen.add(key);
        const room = roomAt(plan, x, z);
        if (room) rooms.add(room.id);
        queue.push([i + 1, j], [i - 1, j], [i, j + 1], [i, j - 1]);
      }
      expect([...rooms].sort()).toEqual(plan.rooms.map((r) => r.id).sort());
    });

    test("every room has a free place to stand and look around", () => {
      for (const room of plan.rooms) {
        const { x, z } = lookout(plan, look.pieces, room.id);
        expect(roomAt(plan, x, z)?.id).toBe(room.id);
        expect(open(plan, obstacles(plan, look.pieces), x, z)).toBe(true);
      }
    });

    test("a new piece finds a free place", () => {
      for (const kind of Object.keys(kinds) as KindId[]) {
        const found = place(plan, [], kind, 0, 0);
        expect(found && fits(plan, found, [])).toBe(true);
      }
    });
  });

describe("moving", () => {
  const [flat] = everyPlan;

  test("a piece close to a wall goes against it", () => {
    const sofa = settle(flat, free("sofa", 0, 0), -2.9, -2.85);
    expect(sofa.z).toBeCloseTo(-3.4 + 0.475);
    expect(fits(flat, sofa, [])).toBe(true);
  });

  test("a picture turns to the wall that it hangs on, and stays clear of windows", () => {
    const west = settle(flat, free("painting", 0, 0), -4, -2);
    expect([west.turn, west.x]).toEqual([2, -4.4 + 0.025]);
    const north = settle(flat, free("tall_painting", 0, 0), -2, -3.4);
    expect(fits(flat, north, [])).toBe(true);
    expect(north.z === -3.4 + 0.025 && north.x > -3.7 && north.x < -0.3).toBe(false);
  });

  test("nothing blocks a door, a wall or another piece", () => {
    expect(fits(flat, free("sofa", 0.4, 1.8, 6), [])).toBe(false);
    expect(fits(flat, free("sofa", 1, -1), [])).toBe(false);
    expect(fits(flat, free("armchair", -2, -1, 1), [])).toBe(true);
    expect(fits(flat, free("armchair", -2, -1, 1), [{ ...free("sofa", -2.4, -1.5), id: 1 }])).toBe(false);
    expect(fits(flat, free("rug", -2, -1), [{ ...free("sofa", -2.4, -1.5), id: 1 }])).toBe(true);
  });
});

describe("the keys", () => {
  const [flat] = everyPlan,
    bare = { ...firstLook(flat), pieces: [] as Piece[] };

  test("a push over another piece ends on its far side", () => {
    const chair = free("armchair", -3, 0),
      table = { ...free("coffee_table", -2, 0), id: 1 };
    const [moved] = pushed(flat, { ...bare, pieces: [chair, table] }, chair, 0.1, 0)!.pieces;
    expect(moved.x).toBeGreaterThan(table.x);
    expect(fits(flat, moved, [table])).toBe(true);
  });

  test("a turn that has no room goes on to the next one that has", () => {
    for (const plan of everyPlan) {
      const look = firstLook(plan);
      for (const piece of look.pieces) {
        const next = turned(plan, look, piece, 1),
          now = next?.pieces.find((p) => p.id === piece.id);
        if (now) expect(now.turn !== piece.turn && fits(plan, now, look.pieces)).toBe(true);
      }
    }
    const picture = free("painting", -4.4, -2, 2);
    expect(turned(flat, { ...bare, pieces: [picture] }, picture, 1)).toBeUndefined();
  });
});

test("a flat has a place in every city, in no building", () => {
  for (const [i, size] of [0, 35, 70, 100].entries())
    for (const style of ["british", "desert", "modern"] as const) {
      const city = planCity({ seed: 31 + i, size, economy: 60, style }),
        { x, y, z } = outlook(city, 6);
      expect(y).toBeGreaterThan(6 * storey);
      expect([...city.buildings, ...Object.values(city.venues)].some((b) => Math.abs(b.x - x) < b.width / 2 && Math.abs(b.z - z) < b.depth / 2)).toBe(false);
    }
});

test("an odd save is still drawn", () => {
  const [plan] = everyPlan,
    first = firstLook(plan);
  const odd = {
    rooms: [{ room: "living", paint: 200, floor: 2, feature: 1, curtain: 0 }, { room: "cellar", paint: 1, floor: 1, feature: 1, curtain: 1 }],
    kitchen: [99, 1] as [number, number],
    pieces: [free("sofa", -2, -2), free("sofa", -2, 1), { ...free("sofa", -2, -2), kind: "hammock" }, { ...free("rug", -2, -1), tint: cloths.length, id: 4 }],
  };
  const drawn = tidy(plan, odd);
  expect(drawn.rooms.map((r) => r.room)).toEqual(first.rooms.map((r) => r.room));
  expect(drawn.rooms[0]).toEqual({ room: "living", paint: 0, floor: 2, feature: 1, curtain: 0 });
  expect(drawn.kitchen).toEqual([0, 1]);
  expect(drawn.pieces.map((p) => [p.kind, p.tint])).toEqual([["sofa", 0], ["sofa", 0], ["rug", 0]]);
  expect(new Set(drawn.pieces.map((p) => p.id)).size).toBe(drawn.pieces.length);
});
