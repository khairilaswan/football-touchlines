import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { parseAthlete, PART, type AthleteMeta } from "./athleteModel";
import type { Identity } from "./identity";
import { headwear, MARKS, paintMarks, patches, planMarks, type Place } from "./skinMarks";

const dir = new URL("./maps/athlete/", import.meta.url);
const meta = JSON.parse(readFileSync(new URL("athlete.json", dir), "utf8")) as AthleteMeta;
const file = readFileSync(new URL("athlete.bin", dir));
const bin = file.buffer.slice(file.byteOffset, file.byteOffset + file.byteLength);

const plan = (a: Partial<Identity["a"]>, seed = 77) => planMarks({ a: a as Identity["a"], seed });
const everywhere = ["left_arm", "right_arm", "neck", "hand", "leg"];
const covered = (size: number): Partial<Identity["a"]> => ({
  freckles: 95,
  moles: 4,
  blemishes: 20,
  age_spots: 20,
  wrinkles: 90,
  scars: ["face", "hand", "leg"].map((place) => ({ place, size })),
  tattoos: everywhere.map((place) => ({ place, size })),
});

test("a player with no marks has nothing to paint", () => {
  assert.deepEqual(plan({}), []);
  assert.deepEqual(plan({ freckles: 0, moles: 0, blemishes: 0, wrinkles: 0, scars: [], tattoos: [] }), []);
});

test("the same player always has the same marks, and two players differ", () => {
  assert.deepEqual(plan(covered(2), 5), plan(covered(2), 5));
  assert.notDeepEqual(plan(covered(2), 5), plan(covered(2), 6));
});

test("new ink leaves every older mark where it was", () => {
  const before = plan({ freckles: 60, moles: 3, scars: [{ place: "face", size: 1 }], tattoos: [{ place: "left_arm", size: 2 }] });
  const after = plan({ freckles: 60, moles: 3, scars: [{ place: "face", size: 1 }], tattoos: [{ place: "left_arm", size: 2 }, { place: "leg", size: 3 }] });
  assert.ok(after.length > before.length);
  assert.deepEqual(after.slice(0, before.length), before);
});

test("tattoos on the chest and back stay under the shirt", () => {
  assert.deepEqual(plan({ tattoos: [{ place: "chest", size: 3 }, { place: "back", size: 3 }] }), []);
  assert.deepEqual(plan({ tattoos: [{ place: "face", size: 3 }] }), [], "no tattoo is ever drawn on a face");
});

test("a hand or a leg is marked on one side only", () => {
  const sides = new Set<Place>();
  for (let seed = 0; seed < 40; seed++) {
    for (const limb of ["hand", "leg"]) {
      const places = new Set(plan({ tattoos: [{ place: limb, size: 2 }] }, seed).map((s) => s.place));
      assert.equal(places.size, 1);
      sides.add([...places][0]);
    }
  }
  assert.equal(sides.size, 4, "both sides are used across the squad");
});

test("marks hold usable numbers and land on their own patch", () => {
  let total = 0,
    hidden = 0;
  for (let seed = 0; seed < 60; seed++) {
    for (const size of [1, 2, 3]) {
      for (const { place, alpha, width, points } of plan(covered(size), seed)) {
        const [, , w, h] = patches[place].at;
        assert.ok(alpha > 0 && alpha <= 1 && width >= 0);
        assert.ok(points.length >= 2 && points.length % 2 === 0 && points.every(Number.isFinite));
        const across = points.filter((_, i) => i % 2 === 0),
          down = points.filter((_, i) => i % 2 === 1);
        // Limbs wrap, so a mark may cross the seam, but never by a whole turn.
        const slack = patches[place].axis ? w : 0;
        total++;
        if (Math.max(...across) < -slack || Math.min(...across) > w + slack || Math.max(...down) < 0 || Math.min(...down) > h) hidden++;
      }
    }
  }
  // The odd tip of a big design may run up under a collar or a hem.
  assert.ok(hidden < total * 0.005, `${hidden} of ${total} marks fall outside`);
});

test("freckles, moles and age spots stay off the eyes", () => {
  for (let seed = 0; seed < 40; seed++) {
    for (const { place, points } of plan({ freckles: 95, moles: 4, age_spots: 20 }, seed)) {
      if (place !== "face") continue;
      const [x, y] = points;
      assert.ok(Math.hypot((Math.abs(x - 56) - 21.7) / 13, (y - 81) / 8) > 1);
    }
  }
});

test("the patches tile the picture without overlapping", () => {
  const used = new Uint8Array(MARKS * MARKS);
  for (const { at } of Object.values(patches)) {
    const [x, y, w, h] = at;
    assert.ok([x, y, w, h].every((v) => v % 8 === 0), "edges stay clean three mip levels down");
    assert.ok(x + w <= MARKS && y + h <= MARKS);
    for (let j = y; j < y + h; j++) for (let i = x; i < x + w; i++) assert.equal(used[j * MARKS + i]++, 0);
  }
});

test("the patches cover all the bare skin a kit leaves on the model", () => {
  const drawn = parseAthlete(meta, bin).geometry(0, -1);
  const part = new Uint8Array(bin, meta.part, meta.count);
  const { position, detail } = drawn.attributes;
  const seen = { arm: 0, hand: 0, leg: 0 };
  const inside = (place: Place, y: number) => assert.ok(y > patches[place].from && y < patches[place].to, `${place} at ${y}`);
  for (const v of new Set(drawn.getIndex()!.array)) {
    if (part[v] !== PART.skin) continue;
    const side = Math.abs(position.getX(v)),
      y = position.getY(v);
    if (side > 0.12 && y > -0.13 && y < 0.38) {
      // The hand mask stops just short of the wrist, where the arm patch ends.
      if (y > patches.left_arm.from) inside("left_arm", y);
      else inside("left_hand", y);
      seen.arm++;
    } else if (detail.getY(v) > 0.5) {
      assert.ok(side > 0.12);
      inside("left_hand", y);
      seen.hand++;
    } else if (y < 0) {
      // Skin above the patch is inside the shorts.
      assert.ok(y > patches.left_leg.from, "leg at " + y);
      if (y < patches.left_leg.to) seen.leg++;
    }
  }
  assert.ok(seen.arm > 500 && seen.hand > 500 && seen.leg > 300, JSON.stringify(seen));
  assert.equal(patches.left_hand.to, patches.left_arm.from, "the hand starts where the arm ends");
  assert.equal(patches.neck.to, patches.face.from, "the face starts where the neck ends");
});

test("painting starts from a clean picture and repeats a mark across a limb's seam", () => {
  const calls: string[] = [];
  const g = new Proxy({} as Record<string, unknown>, {
    get: (_, key: string) => () => void calls.push(key),
    set: () => true,
  }) as unknown as CanvasRenderingContext2D;
  paintMarks(g, []);
  assert.deepEqual(calls, ["fillRect"], "a substitute never inherits another player's ink");
  const count = (place: Place) => {
    calls.length = 0;
    paintMarks(g, [{ place, tone: "ink", alpha: 1, width: 2, points: [1, 1] }]);
    assert.ok(calls.includes("clip"), "a mark cannot spill into the next patch");
    return calls.filter((c) => c === "arc").length;
  };
  assert.equal(count("left_arm"), 3);
  assert.equal(count("face"), 1);
});

test("headwear follows the player's accessory", () => {
  const worn = (a: Partial<Identity["a"]>) => headwear(a as Identity["a"]);
  assert.deepEqual(worn({}), [0, 0]);
  assert.deepEqual(worn({ hair_accessory: "hair_tie" }), [0, 0]);
  assert.equal(worn({ hair_accessory: "headband" })[1], 0);
  assert.equal(worn({ hair_accessory: "alice_band" })[1], 1);
  assert.ok(worn({ hair_accessory: "bandana" })[0] > worn({ hair_accessory: "headband" })[0]);
  assert.ok(worn({ hair_style: "Headband" })[0] > 0);
});
