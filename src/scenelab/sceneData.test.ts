import test from "node:test";
import assert from "node:assert/strict";
import {
  CLUB_THEMES,
  FORMATIONS,
  getClubTheme,
  getFormationSpec,
  getTimePalette,
  isFloodlit,
  sparklinePoints,
  type LabFormationKey,
} from "./sceneData";

test("club themes provide distinct palettes and fallback safely to Chelsea", () => {
  assert.equal(CLUB_THEMES.length >= 4, true);
  assert.equal(getClubTheme("liverpool").shortCode, "LIV");
  assert.equal(getClubTheme("dortmund").primary, "#eab308");
  assert.equal(getClubTheme("unknown-club").id, "chelsea");
});

test("every formation defines 11 players with valid passing lane indices", () => {
  const keys: LabFormationKey[] = ["4-2-3-1", "4-3-3", "3-4-2-1"];
  for (const key of keys) {
    const spec = getFormationSpec(key);
    assert.equal(spec.nodes.length, 11, `${key} should have 11 players`);
    assert.equal(spec.nodes[0].role, "GK");
    assert.ok(spec.lanes.length >= 4);
    for (const [a, b] of spec.lanes) {
      assert.ok(a >= 0 && a < 11 && b >= 0 && b < 11, `invalid lane [${a},${b}] in ${key}`);
    }
  }
  assert.ok(FORMATIONS["4-2-3-1"]);
});

test("time-of-day lighting activates floodlights and desk lamp only at night", () => {
  assert.equal(isFloodlit("morning"), false);
  assert.equal(isFloodlit("afternoon"), false);
  assert.equal(isFloodlit("night"), true);
  assert.equal(getTimePalette("morning").deskLampOn, false);
  assert.equal(getTimePalette("night").deskLampOn, true);
  assert.equal(getTimePalette("morning").clock, "08:30");
  assert.equal(getTimePalette("night").clock, "20:30");
});

test("sparklinePoints generates monotonic x coordinates within bounding box", () => {
  const pts = sparklinePoints([7, 5, 4, 2, 1], 10, 20, 200, 80);
  const pairs = pts.split(" ").map((p) => p.split(",").map(Number));
  assert.equal(pairs.length, 5);
  assert.equal(pairs[0][0], 10);
  assert.equal(pairs[4][0], 210);
  // Position 1 (top of league) should sit at y0 = 20
  assert.equal(pairs[4][1], 20);
});
