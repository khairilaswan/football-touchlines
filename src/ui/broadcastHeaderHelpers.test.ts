import test from "node:test";
import assert from "node:assert/strict";
import {
  clampPercent,
  formatAbilityReadout,
  normalizeTintHex,
  positionGroupTone,
  reputationLabel,
  scoreToHalfStars,
} from "./broadcastHeaderHelpers";

test("clampPercent bounds finite and non-finite values to 0..100", () => {
  assert.equal(clampPercent(92.4), 92);
  assert.equal(clampPercent(-14), 0);
  assert.equal(clampPercent(135), 100);
  assert.equal(clampPercent(Number.NaN), 0);
});

test("scoreToHalfStars converts 0-100 and 0-200 scales to half-star increments", () => {
  assert.equal(scoreToHalfStars(96, 100), 5);
  assert.equal(scoreToHalfStars(90, 100), 4.5);
  assert.equal(scoreToHalfStars(78, 100), 4);
  assert.equal(scoreToHalfStars(180, 200), 4.5);
  assert.equal(scoreToHalfStars(5, 100), 0.5);
});

test("reputationLabel maps thresholds cleanly", () => {
  assert.equal(reputationLabel(92), "Worldwide");
  assert.equal(reputationLabel(74), "Continental");
  assert.equal(reputationLabel(55), "National");
  assert.equal(reputationLabel(34), "Regional");
  assert.equal(reputationLabel(12), "Local");
});

test("positionGroupTone maps positions to GK, DEF, MID, ATT", () => {
  assert.equal(positionGroupTone("GK"), "gk");
  assert.equal(positionGroupTone("CB"), "def");
  assert.equal(positionGroupTone("LB"), "def");
  assert.equal(positionGroupTone("CM"), "mid");
  assert.equal(positionGroupTone("DM"), "mid");
  assert.equal(positionGroupTone("ST (C)"), "att");
  assert.equal(positionGroupTone("RW"), "att");
});

test("formatAbilityReadout handles exact values and fog-of-war ranges on 100 and 20 scales", () => {
  const exact100 = formatAbilityReadout(94, "100");
  assert.equal(exact100.label, "94");
  assert.equal(exact100.pct, 94);
  assert.equal(exact100.isRange, false);

  const exact20 = formatAbilityReadout(94, "20");
  assert.equal(exact20.label, "19");
  assert.equal(exact20.pct, 94);

  const fog100 = formatAbilityReadout(75, "100", [68, 84]);
  assert.equal(fog100.label, "68–84");
  assert.equal(fog100.pct, 76);
  assert.equal(fog100.rangeMinPct, 68);
  assert.equal(fog100.rangeMaxPct, 84);
  assert.equal(fog100.isRange, true);

  const fog20 = formatAbilityReadout(75, "20", [68, 84]);
  assert.equal(fog20.label, "14–17");
});

test("normalizeTintHex validates 3- and 6-digit hex and falls back safely", () => {
  assert.equal(normalizeTintHex("#dc2626"), "#dc2626");
  assert.equal(normalizeTintHex("#f0a"), "#ff00aa");
  assert.equal(normalizeTintHex("not-a-hex", "#00e5ff"), "#00e5ff");
  assert.equal(normalizeTintHex(null, "#d4ff00"), "#d4ff00");
});
