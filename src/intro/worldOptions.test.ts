import test from "node:test";
import assert from "node:assert/strict";
import {
  DEFAULT_WORLD_DB,
  WORLD_CHOICES,
  WORLD_STEP_SUBTITLE,
  worldActionLabel,
  worldBusyLabel,
  worldReadyNote,
  worldSummaryHeadline,
} from "./worldOptions";

test("defaults to the main database option for A brand-new world", () => {
  assert.equal(DEFAULT_WORLD_DB, "main");
  const main = WORLD_CHOICES.find((c) => c.key === "main");
  assert.ok(main);
  assert.equal(main.title, "A brand-new world");
  assert.match(main.description, /2026\/27/);
  assert.doesNotMatch(WORLD_STEP_SUBTITLE, /Every world is fictional/i);
  assert.match(WORLD_STEP_SUBTITLE, /2026\/27/);
});

test("returns clear action and busy labels for each world source", () => {
  assert.equal(worldBusyLabel("main"), "Loading main database…");
  assert.equal(worldBusyLabel("seed"), "Building the world…");
  assert.equal(worldBusyLabel("pack"), "Importing world…");

  assert.equal(worldActionLabel("main", false), "Load world");
  assert.equal(worldActionLabel("main", true), "Next");
  assert.equal(worldActionLabel("seed", false), "Build world");
  assert.equal(worldActionLabel("seed", true), "Next");
  assert.equal(worldActionLabel("pack", false), "Choose file…");
  assert.equal(worldActionLabel("pack", true), "Choose file…");
});

test("formats ready status and summary headlines for main, seed, and pack databases", () => {
  const sample = { seed: 2026, clubs: 184, players: 9420 };
  assert.equal(worldReadyNote("main", sample), "Loaded: main 2026/27 database, 184 clubs, 9,420 players.");
  assert.equal(worldReadyNote("seed", sample), "Built: seed 2026, 184 clubs, 9,420 players.");

  assert.equal(worldSummaryHeadline("main", 2026, "Sat 8 Aug 2026"), "Main 2026/27 database · starts Sat 8 Aug 2026");
  assert.equal(worldSummaryHeadline("pack", 2026, "Sat 8 Aug 2026"), "Custom database · starts Sat 8 Aug 2026");
  assert.equal(worldSummaryHeadline("seed", 2026, "Sat 8 Aug 2026"), "Seed 2026 · starts Sat 8 Aug 2026");
});
