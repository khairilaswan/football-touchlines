import test from "node:test";
import assert from "node:assert/strict";
import {
  PREVIEW_PLAYERS,
  attrTierFrom20,
  formatImpactArrow,
  formatPreviewAttr,
  formatRawScore,
  resolvePdsAttrV2,
  resolveRoleHighlight,
  trendMeta,
} from "./playerAttributesPreviewHelpers";

test("formatPreviewAttr formats 0-20 and 0-100 scales cleanly", () => {
  assert.equal(formatPreviewAttr(19, "20"), "19");
  assert.equal(formatPreviewAttr(20, "100"), "98");
  assert.equal(formatPreviewAttr(1, "100"), "5");
});

test("formatRawScore handles PDS over-cap above 100 cleanly", () => {
  assert.equal(formatRawScore(106, "100"), "106");
  assert.equal(formatRawScore(106, "20"), "22");
  assert.equal(formatRawScore(100.2, "20"), "20+");
});

test("formatImpactArrow maps matchday_impact values to directional arrows", () => {
  assert.equal(formatImpactArrow(2)?.sym, "▲▲");
  assert.equal(formatImpactArrow(1)?.sym, "▲");
  assert.equal(formatImpactArrow(0), null);
  assert.equal(formatImpactArrow(-1)?.sym, "▼");
  assert.equal(formatImpactArrow(-2)?.sym, "▼▼");
});

test("resolvePdsAttrV2 obeys Midweek, Matchday qualitative, and Numbers modes", () => {
  const gk = PREVIEW_PLAYERS[0];
  const reflexes = gk.columns.left.find((a) => a.key === "reflexes")!;
  const accel = gk.columns.right.find((a) => a.key === "acceleration")!;

  // 1. Midweek (default): pure base number, no PDS highlight
  const midRef = resolvePdsAttrV2(reflexes, "20", "midweek", true);
  assert.equal(midRef.displayVal, "19");
  assert.equal(midRef.pdsState, "none");
  assert.equal(midRef.deltaText, null);

  // 2. Matchday (default qualitative): keeps BASE number, highlights badge qualitatively
  const mdRef = resolvePdsAttrV2(reflexes, "20", "matchday", true);
  assert.equal(mdRef.displayVal, "19");
  assert.equal(mdRef.pdsState, "gold");
  assert.equal(mdRef.deltaText, null);
  assert.match(mdRef.pdsTooltip ?? "", /Matchday surge/);

  const mdAcc = resolvePdsAttrV2(accel, "20", "matchday", true);
  assert.equal(mdAcc.displayVal, "11");
  assert.equal(mdAcc.pdsState, "down");

  // 3. Numbers mode (pdsNumbers=true): shows boosted over-cap value + exact delta (19 + 3 = 22)
  const numRef = resolvePdsAttrV2(reflexes, "20", "numbers", true);
  assert.equal(numRef.displayVal, "22");
  assert.equal(numRef.pdsState, "gold");
  assert.equal(numRef.deltaText, "+3");

  // 4. Counterplay clearing a negative state removes its PDS modifier
  const clearedAcc = resolvePdsAttrV2(accel, "20", "numbers", true, new Set(["heavy-legs"]));
  assert.equal(clearedAcc.displayVal, "11");
  assert.equal(clearedAcc.pdsState, "none");
  assert.equal(clearedAcc.deltaText, null);
});

test("attrTierFrom20 assigns accurate tiers", () => {
  assert.equal(attrTierFrom20(20), "elite");
  assert.equal(attrTierFrom20(15), "good");
  assert.equal(attrTierFrom20(11), "mid");
  assert.equal(attrTierFrom20(7), "low");
});

test("resolveRoleHighlight and trendMeta work cleanly", () => {
  const gk = PREVIEW_PLAYERS[0];
  const active = resolveRoleHighlight(gk.roles, "gk");
  assert.equal(active.keySet.has("reflexes"), true);
  assert.deepEqual(trendMeta("up"), { sym: "↗", label: "Training: rising" });
  assert.equal(trendMeta(null), null);
});
