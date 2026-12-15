import test from "node:test";
import assert from "node:assert/strict";
import { gkKitColours, jerseyNumberInk, layoutOverviewPitchSlots } from "./pitchLayout";

const FOUR_THREE_THREE = [
  { position: "GK", x: 0.06, y: 0.5 },
  { position: "LB", x: 0.24, y: 0.14 },
  { position: "CB", x: 0.22, y: 0.38 },
  { position: "CB", x: 0.22, y: 0.62 },
  { position: "RB", x: 0.24, y: 0.86 },
  { position: "DM", x: 0.42, y: 0.5 },
  { position: "CM", x: 0.52, y: 0.3 },
  { position: "CM", x: 0.52, y: 0.7 },
  { position: "LW", x: 0.74, y: 0.18 },
  { position: "ST", x: 0.78, y: 0.5 },
  { position: "RW", x: 0.74, y: 0.82 },
];

test("anchors GK near left box and spreads outfield across full horizontal pitch", () => {
  const laid = layoutOverviewPitchSlots(FOUR_THREE_THREE);
  assert.equal(laid.length, 11);

  // GK anchored on left
  assert.equal(laid[0].isGk, true);
  assert.equal(laid[0].leftPct, 9.5);
  assert.equal(laid[0].topPct, 50);

  // Outfield spans from backline (~25%) to striker (~86%), eliminating right-side dead void
  const outfield = laid.slice(1);
  const minX = Math.min(...outfield.map((p) => p.leftPct));
  const maxX = Math.max(...outfield.map((p) => p.leftPct));
  assert.ok(minX >= 24 && minX <= 26, `expected backline near 25%, got ${minX}`);
  assert.ok(maxX >= 84 && maxX <= 87, `expected striker near 86%, got ${maxX}`);

  // All markers remain well within safe margins
  for (const p of laid) {
    assert.ok(p.leftPct >= 8 && p.leftPct <= 90, `leftPct out of bounds: ${p.leftPct}`);
    assert.ok(p.topPct >= 12 && p.topPct <= 88, `topPct out of bounds: ${p.topPct}`);
  }
});

test("separates tightly clustered central slots so labels do not collide", () => {
  const crowded = [
    { position: "GK", x: 0.06, y: 0.5 },
    { position: "CM", x: 0.5, y: 0.49 },
    { position: "CM", x: 0.5, y: 0.51 },
    { position: "ST", x: 0.78, y: 0.5 },
  ];
  const laid = layoutOverviewPitchSlots(crowded);
  const dy = Math.abs(laid[2].topPct - laid[1].topPct);
  assert.ok(dy >= 12, `expected crowded midfielders to separate vertically, got dy=${dy}`);
});

test("gkKitColours avoids clashing with yellow kits", () => {
  const againstBlue = gkKitColours("#1d4ed8");
  assert.equal(againstBlue.primary, "#f59e0b");

  const againstYellow = gkKitColours("#facc15");
  assert.equal(againstYellow.primary, "#10b981");
});

test("jerseyNumberInk picks dark ink on light shirts and white ink on dark shirts", () => {
  assert.equal(jerseyNumberInk("#ffffff"), "#0b1020");
  assert.equal(jerseyNumberInk("#facc15"), "#0b1020");
  assert.equal(jerseyNumberInk("#034694"), "#ffffff");
  assert.equal(jerseyNumberInk("#c8102e"), "#ffffff");
});
