import test from "node:test";
import assert from "node:assert/strict";
import { compareSortKeys, inferInitialDirection, parseSortValue } from "./tableSort";

test("parseSortValue parses currency, scaled wages, percentages, and signed deltas", () => {
  const m = parseSortValue("£52.0M");
  const k = parseSortValue("£40k/wk");
  const neg = parseSortValue("-£40k/wk");
  const pct = parseSortValue("84%");
  const delta = parseSortValue("+3 →");
  const negDelta = parseSortValue("-12 ↓");

  assert.equal(m.kind, "number");
  assert.equal(m.num, 52_000_000);
  assert.equal(k.num, 40_000);
  assert.equal(neg.num, -40_000);
  assert.equal(pct.num, 84);
  assert.equal(delta.num, 3);
  assert.equal(negDelta.num, -12);
  assert.ok(compareSortKeys(m, k, "desc") < 0);
  assert.ok(compareSortKeys(negDelta, delta, "asc") < 0);
});

test("parseSortValue parses positions, stars, and dates in natural order", () => {
  const gk = parseSortValue("GK");
  const cb = parseSortValue("CB");
  const st = parseSortValue("ST");
  assert.ok(compareSortKeys(gk, cb, "asc") < 0);
  assert.ok(compareSortKeys(cb, st, "asc") < 0);

  const fourStars = parseSortValue("★★★★☆");
  const threeHalf = parseSortValue("★★★½");
  assert.equal(fourStars.num, 4);
  assert.equal(threeHalf.num, 3.5);
  assert.ok(compareSortKeys(fourStars, threeHalf, "desc") < 0);

  const earlier = parseSortValue("2026-08-17");
  const later = parseSortValue("2026-09-07");
  assert.ok(compareSortKeys(earlier, later, "asc") < 0);
});

test("empty/dash cells always sink to the bottom in both directions", () => {
  const dash = parseSortValue("—");
  const val = parseSortValue("24");
  assert.ok(compareSortKeys(dash, val, "asc") > 0);
  assert.ok(compareSortKeys(dash, val, "desc") > 0);
});

test("inferInitialDirection defaults numeric columns to desc and text columns to asc", () => {
  assert.equal(inferInitialDirection([parseSortValue("21"), parseSortValue("35"), parseSortValue("19")]), "desc");
  assert.equal(
    inferInitialDirection([parseSortValue("Cole Palmer"), parseSortValue("Reece James"), parseSortValue("Moisés Caicedo")]),
    "asc",
  );
});
