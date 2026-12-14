import test from "node:test";
import assert from "node:assert/strict";
import {
  PREVIEW_PLAYERS,
  attrTierFrom20,
  formatPreviewAttr,
  formatRawScore,
  resolvePdsAttr,
  resolveRoleHighlight,
  trendMeta,
} from "./playerAttributesPreviewHelpers";

test("formatPreviewAttr formats 0-20 and 0-100 scales cleanly", () => {
  assert.equal(formatPreviewAttr(19, "20"), "19");
  assert.equal(formatPreviewAttr(20, "100"), "98");
  assert.equal(formatPreviewAttr(1, "100"), "5");
  assert.equal(formatPreviewAttr(25, "20"), "20");
});

test("formatRawScore handles PDS over-cap above 100 cleanly", () => {
  assert.equal(formatRawScore(106, "100"), "106");
  assert.equal(formatRawScore(106, "20"), "21");
  assert.equal(formatRawScore(102, "20"), "20+");
});

test("resolvePdsAttr distinguishes gold over-cap, up, down, and base mode", () => {
  const gk = PREVIEW_PLAYERS[0];
  const reflexes = gk.columns.left.find((a) => a.key === "reflexes")!;
  const handling = gk.columns.left.find((a) => a.key === "handling")!;
  const accel = gk.columns.right.find((a) => a.key === "acceleration")!;

  // Live PDS mode
  const liveRef = resolvePdsAttr(reflexes, "20", true);
  assert.equal(liveRef.pdsState, "gold");
  assert.equal(liveRef.deltaText, "+3");
  assert.equal(liveRef.displayVal, "21");

  const liveHand = resolvePdsAttr(handling, "20", true);
  assert.equal(liveHand.pdsState, "up");
  assert.equal(liveHand.deltaText, "+2");
  assert.equal(liveHand.displayVal, "16");

  const liveAcc = resolvePdsAttr(accel, "20", true);
  assert.equal(liveAcc.pdsState, "down");
  assert.equal(liveAcc.deltaText, "-2");
  assert.equal(liveAcc.displayVal, "9");

  // Base mode disables PDS modifiers cleanly
  const baseRef = resolvePdsAttr(reflexes, "20", false);
  assert.equal(baseRef.pdsState, "none");
  assert.equal(baseRef.deltaText, null);
  assert.equal(baseRef.displayVal, "19");
});

test("attrTierFrom20 assigns accurate tiers", () => {
  assert.equal(attrTierFrom20(20), "elite");
  assert.equal(attrTierFrom20(16), "elite");
  assert.equal(attrTierFrom20(15), "good");
  assert.equal(attrTierFrom20(13), "good");
  assert.equal(attrTierFrom20(12), "mid");
  assert.equal(attrTierFrom20(10), "mid");
  assert.equal(attrTierFrom20(9), "low");
  assert.equal(attrTierFrom20(6), "low");
});

test("resolveRoleHighlight returns key and preferable attribute sets for active role", () => {
  const gk = PREVIEW_PLAYERS[0];
  const active = resolveRoleHighlight(gk.roles, "gk");
  assert.equal(active.activeRole?.name, "Goalkeeper");
  assert.equal(active.keySet.has("reflexes"), true);
  assert.equal(active.prefSet.has("command"), true);

  const cleared = resolveRoleHighlight(gk.roles, "");
  assert.equal(cleared.activeRole, null);
  assert.equal(cleared.keySet.size, 0);
  assert.equal(cleared.prefSet.size, 0);
});

test("trendMeta maps training direction symbols and labels", () => {
  assert.deepEqual(trendMeta("up"), { sym: "↗", label: "Training: rising" });
  assert.deepEqual(trendMeta("down"), { sym: "↘", label: "Training: dipping" });
  assert.equal(trendMeta(null), null);
  assert.equal(trendMeta(undefined), null);
});
