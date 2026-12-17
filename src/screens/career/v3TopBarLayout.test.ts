import test from "node:test";
import assert from "node:assert/strict";
import {
  COMPACT_TOOLS_BREAKPOINT,
  computeVisiblePillarCount,
  computeVisibleSubLinkCount,
  estimatePillarWidth,
  estimateSubLinkWidth,
  filterQuickBookmarks,
  shouldCompactUtilityTools,
} from "./v3TopBarLayout";

const NINE_PILLARS = [110, 88, 92, 128, 72, 108, 74, 106, 82]; // sum = 860, + 8*2px gaps = 876px

test("computeVisiblePillarCount keeps all pillars when they fit", () => {
  assert.equal(computeVisiblePillarCount(900, NINE_PILLARS), 9);
  assert.equal(computeVisiblePillarCount(876, NINE_PILLARS), 9);
});

test("computeVisiblePillarCount tucks overflowing pillars into More with reserved button width", () => {
  // 875px is 1px short of 876 -> needs More button (82 + 2 = 84px), budget = 791px.
  // First 8 pillars = 778 + 7*2 = 792 > 791 -> 7 pillars fit cleanly!
  assert.equal(computeVisiblePillarCount(875, NINE_PILLARS), 7);
  // At 877px, all 9 fit with no More button.
  assert.equal(computeVisiblePillarCount(877, NINE_PILLARS), 9);
  // At 620px: budget = 536 -> 110+2+88+2+92+2+128+2+72 = 498 <= 536, next +110 = 608 > 536 -> 5 pillars.
  assert.equal(computeVisiblePillarCount(620, NINE_PILLARS), 5);
});

test("computeVisiblePillarCount respects minVisible on extreme squeeze and handles empty list", () => {
  assert.equal(computeVisiblePillarCount(120, NINE_PILLARS), 1);
  assert.equal(computeVisiblePillarCount(0, NINE_PILLARS), 1);
  assert.equal(computeVisiblePillarCount(500, []), 0);
});

test("shouldCompactUtilityTools triggers strictly below breakpoint", () => {
  assert.equal(shouldCompactUtilityTools(COMPACT_TOOLS_BREAKPOINT), false);
  assert.equal(shouldCompactUtilityTools(1920), false);
  assert.equal(shouldCompactUtilityTools(1599), true);
  assert.equal(shouldCompactUtilityTools(1422), true);
  assert.equal(shouldCompactUtilityTools(1024), true);
});

test("estimatePillarWidth scales sensibly with label length, badge, and compact mode", () => {
  const wideNoBadge = estimatePillarWidth("WORLD", 0, false);
  const wideWithBadge = estimatePillarWidth("SOCIAL", 37, false);
  const compactNoBadge = estimatePillarWidth("WORLD", 0, true);
  assert.ok(wideWithBadge > wideNoBadge);
  assert.ok(compactNoBadge < wideNoBadge);
});

test("computeVisibleSubLinkCount folds overflowing Tier-2 sub-bar links cleanly into More", () => {
  const compSubLinks = [76, 128, 98, 114, 96, 102, 74, 78]; // 8 tabs = 766 + 14 = 780px
  assert.equal(computeVisibleSubLinkCount(820, compSubLinks), 8);
  assert.equal(computeVisibleSubLinkCount(780, compSubLinks), 8);
  // 740px cannot fit Referees -> reserves 74+2=76px -> budget 664px -> 6 tabs fit (614 + 10 = 624 <= 664; +74 = 700 > 664)
  assert.equal(computeVisibleSubLinkCount(740, compSubLinks), 6);
  // Extreme squeeze still keeps minVisible=2
  assert.equal(computeVisibleSubLinkCount(180, compSubLinks), 2);
});

test("estimateSubLinkWidth grows with label length and badge count", () => {
  assert.ok(estimateSubLinkWidth("Fixtures & Calendar", 0) > estimateSubLinkWidth("Overview", 0));
  assert.ok(estimateSubLinkWidth("Inbox", 13) > estimateSubLinkWidth("Inbox", 0));
});

test("filterQuickBookmarks hides bookmarks already belonging to the active pillar", () => {
  const bms = [
    { key: "inbox", label: "Messages" },
    { key: "squad", label: "First Team" },
    { key: "tactics", label: "Tactics" },
    { key: "recruitment", label: "Transfers" },
    { key: "competitions", label: "Competitions" },
  ];
  const compPillarKeys = new Set(["competitions", "fixtures", "tables", "cups", "referees"]);
  const filtered = filterQuickBookmarks(bms, compPillarKeys);
  assert.deepEqual(
    filtered.map((b) => b.key),
    ["inbox", "squad", "tactics", "recruitment"],
  );
});

