import test from "node:test";
import assert from "node:assert/strict";
import {
  CLUB_KIT_PRESETS,
  FORMATIONS,
  SAMPLE_SQUAD,
  SHOWCASE_THEMES,
  THEME_GROUPS,
  contrastRatio,
  deriveClubPalette,
  filterAndSortSquad,
  formatRating,
} from "./themeData";

test("all 7 suggested themes exist and High-Impact Broadcast & Club Culture comes first", () => {
  assert.equal(SHOWCASE_THEMES.length, 7);
  assert.equal(THEME_GROUPS[0].id, "broadcast-culture");
  assert.equal(SHOWCASE_THEMES[0].id, "super-sunday");
  assert.equal(SHOWCASE_THEMES[0].group, "broadcast-culture");

  const broadcastIds = SHOWCASE_THEMES.filter((t) => t.group === "broadcast-culture").map((t) => t.id);
  const daylightIds = SHOWCASE_THEMES.filter((t) => t.group === "daylight-editorial").map((t) => t.id);
  assert.deepEqual(broadcastIds, ["super-sunday", "dynamic-club", "executive-boardroom", "terrace-retro"]);
  assert.deepEqual(daylightIds, ["matchday-editorial", "tunnel-daylight", "tactical-blueprint"]);
});

test("Dynamic Club Kit maintains WCAG AA contrast (>= 4.5:1) for all presets in both light and dark modes", () => {
  for (const club of CLUB_KIT_PRESETS) {
    for (const tone of ["dark", "light"] as const) {
      const palette = deriveClubPalette(club, tone);
      assert.ok(
        palette.contrastAccent >= 4.5,
        `${club.name} (${tone}) accent contrast too low: ${palette.contrastAccent}`,
      );
      assert.ok(
        palette.contrastHeader >= 4.5,
        `${club.name} (${tone}) header contrast too low: ${palette.contrastHeader}`,
      );
      assert.ok(
        contrastRatio(palette.bg, palette.text) >= 10,
        `${club.name} (${tone}) body text contrast too low`,
      );
    }
  }
});

test("Bright yellow club kit (Dortmund) anchors light-mode accent to dark ink for legibility", () => {
  const dortmund = CLUB_KIT_PRESETS.find((c) => c.id === "dortmund");
  assert.ok(dortmund);
  const lightPalette = deriveClubPalette(dortmund, "light");
  assert.equal(lightPalette.accent, "#121212");
  assert.equal(lightPalette.accentText, "#FFFFFF");
});

test("Every formation maps all 11 players onto valid pitch coordinates", () => {
  for (const [name, nodes] of Object.entries(FORMATIONS)) {
    assert.equal(nodes.length, 11, `${name} must have 11 players`);
    const ids = new Set(nodes.map((n) => n.playerId));
    assert.equal(ids.size, 11, `${name} must have 11 distinct players`);
    for (const n of nodes) {
      assert.ok(n.x >= 10 && n.x <= 90, `${name} ${n.slot} x out of bounds`);
      assert.ok(n.y >= 10 && n.y <= 95, `${name} ${n.slot} y out of bounds`);
    }
  }
});

test("Squad filtering, search, sorting, and 0-20 rating conversion work deterministically", () => {
  const mids = filterAndSortSquad(SAMPLE_SQUAD, "MID", "", "rating");
  assert.equal(mids.length, 3);
  assert.equal(mids[0].name, "M. Odegaard");

  const searchHit = filterAndSortSquad(SAMPLE_SQUAD, "ALL", "saka", "rating");
  assert.equal(searchHit.length, 1);
  assert.equal(searchHit[0].shirt, 7);

  const emptyHit = filterAndSortSquad(SAMPLE_SQUAD, "GK", "striker", "rating");
  assert.equal(emptyHit.length, 0);

  assert.equal(formatRating(92, "100"), "92");
  assert.equal(formatRating(92, "20"), "19");
  assert.equal(formatRating(100, "20"), "20");
});

import {
  COMPETITION_CARDS,
  INITIAL_TRAINING_WEEK,
  LIVE_MATCH_FRAMES,
  TRANSFER_TARGETS,
  calculateTrainingImpact,
  evaluateTransferOffer,
} from "./themeData";

test("Transfer offer evaluator returns Accepted, Counter-Offer, and Rejected accurately", () => {
  const target = TRANSFER_TARGETS[0]; // asking 64M
  const accepted = evaluateTransferOffer(target, 65, 84.5);
  assert.equal(accepted.status, "Accepted");
  assert.equal(accepted.remainingBudgetM, 19.5);

  const counter = evaluateTransferOffer(target, 58, 84.5);
  assert.equal(counter.status, "Counter-Offer");

  const rejected = evaluateTransferOffer(target, 42, 84.5);
  assert.equal(rejected.status, "Rejected");

  const overBudget = evaluateTransferOffer(target, 95, 84.5);
  assert.equal(overBudget.status, "Rejected");
  assert.equal(overBudget.probability, 0);
});

test("Training schedule impact balances sharpness and fatigue risk", () => {
  const balanced = calculateTrainingImpact(INITIAL_TRAINING_WEEK);
  assert.ok(balanced.sharpness >= 80 && balanced.sharpness <= 99);
  assert.ok(balanced.fatigueRisk < 65);

  const heavy = calculateTrainingImpact(
    INITIAL_TRAINING_WEEK.map((d) => ({ ...d, focus: "Pressing Drills" })),
  );
  assert.ok(heavy.fatigueRisk > balanced.fatigueRisk);
  assert.ok(LIVE_MATCH_FRAMES.length >= 5);
  assert.equal(COMPETITION_CARDS.length, 4);
});

