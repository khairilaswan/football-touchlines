import test from "node:test";
import assert from "node:assert/strict";
import {
  HUD_PREVIEW_STEPS,
  computeMaxHorizontalShift,
  estimateClusterWidths,
  nextHudStepIndex,
  prevHudStepIndex,
} from "./topBarStabilityData";

test("step navigation wraps cleanly forward and backward", () => {
  assert.equal(nextHudStepIndex(0, 7), 1);
  assert.equal(nextHudStepIndex(6, 7), 0);
  assert.equal(prevHudStepIndex(0, 7), 6);
  assert.equal(prevHudStepIndex(3, 7), 2);
});

test("current layout exhibits significant horizontal jump across Continue states", () => {
  const shift = computeMaxHorizontalShift("current");
  assert.ok(shift.tier1MaxShiftPx >= 40, `expected noticeable Tier-1 jump, got ${shift.tier1MaxShiftPx}px`);
  assert.ok(shift.tier2MaxShiftPx >= 120, `expected large Tier-2 jump, got ${shift.tier2MaxShiftPx}px`);
});

test("Option 1 and Option 2 achieve zero horizontal shift across all steps", () => {
  const opt1 = computeMaxHorizontalShift("option1");
  const opt2 = computeMaxHorizontalShift("option2");
  assert.equal(opt1.tier1MaxShiftPx, 0);
  assert.equal(opt1.tier2MaxShiftPx, 0);
  assert.equal(opt2.tier1MaxShiftPx, 0);
  assert.equal(opt2.tier2MaxShiftPx, 0);
});

test("Option 2 stays wider than Option 1 in Tier 2 due to persistent event status slot", () => {
  const step = HUD_PREVIEW_STEPS[0];
  const w1 = estimateClusterWidths(step, "option1");
  const w2 = estimateClusterWidths(step, "option2");
  assert.equal(w1.tier1RightWidthPx, w2.tier1RightWidthPx);
  assert.ok(w2.tier2RightWidthPx > w1.tier2RightWidthPx);
});
