import test from "node:test";
import assert from "node:assert/strict";
import {
  computeSubAllowance,
  countActiveOverlays,
  normalizeTouchTab,
  type OverlaySettingsSnapshot,
} from "./matchUiHelpers";
import {
  countActiveRailItems,
  structuredInPossession,
  structuredOutOfPossession,
  structuredTransition,
} from "../tactics/structuredInstructions";
import type { Instructions } from "../../../types";

const DEFAULT_OVERLAYS: OverlaySettingsSnapshot = {
  cameraMode: "full",
  scaleView: "broadcast",
  nameMode: "auto",
  hasLiveHeat: false,
  blockView: "off",
  offsideView: "off",
  tickerPos: "below",
  trails: false,
  autoReplay: true,
  varEnabled: true,
};

const BASE_INSTRUCTIONS: Instructions = {
  mentality: 50,
  tempo: 50,
  directness: 50,
  width: 50,
  line_height: 50,
  engagement: 50,
  pressing: 50,
  creative_freedom: 50,
  time_wasting: false,
  build_up: "balanced",
  reception: "balanced",
  focus: "mixed",
  support_runs: "balanced",
  patience: "standard",
  dribbling: "standard",
  cross_style: "mixed",
  shots: "standard",
  on_loss: "balanced",
  trap: "none",
  prevent_short_gk: false,
  line_behaviour: "balanced",
  tackling: "normal",
  cross_engagement: "balanced",
  on_win: "balanced",
  distribution: "mixed",
  gk_speed: "balanced",
  gk_target: "any",
  advanced: {
    play_for_set_pieces: false,
  },
} as unknown as Instructions;

test("countActiveOverlays returns 0 for defaults and counts non-default camera/overlay toggles", () => {
  assert.equal(countActiveOverlays(DEFAULT_OVERLAYS), 0);
  assert.equal(
    countActiveOverlays({
      ...DEFAULT_OVERLAYS,
      cameraMode: "zoom",
      hasLiveHeat: true,
      blockView: "both",
      trails: true,
    }),
    4,
  );
  assert.equal(
    countActiveOverlays({
      ...DEFAULT_OVERLAYS,
      scaleView: "realistic",
      nameMode: "all",
      offsideView: "attacking",
      tickerPos: "overlay",
    }),
    4,
  );
});

test("normalizeTouchTab keeps Tactics and Substitutions distinct while normalizing legacy tabs", () => {
  assert.equal(normalizeTouchTab("tactics", true), "tactics");
  assert.equal(normalizeTouchTab("subs", true), "subs");
  assert.equal(normalizeTouchTab("subs", false), "subs");
  assert.equal(normalizeTouchTab("plan", false), "plan");
  assert.equal(normalizeTouchTab("analysis", false), "analysis");
  assert.equal(normalizeTouchTab("talk", true), "talk");
  assert.equal(normalizeTouchTab("talk", false), "tactics");
  assert.equal(normalizeTouchTab("shape", true), "tactics");
  assert.equal(normalizeTouchTab("in", true), "tactics");
  assert.equal(normalizeTouchTab("out", true), "tactics");
  assert.equal(normalizeTouchTab("transition", true), "tactics");
  assert.equal(normalizeTouchTab("roles", true), "tactics");
});

test("computeSubAllowance accurately tracks used, queued, remaining, and cap", () => {
  assert.deepEqual(computeSubAllowance(0, 5, 0), {
    used: 0,
    queued: 0,
    remaining: 5,
    max: 5,
    canQueueMore: true,
  });
  assert.deepEqual(computeSubAllowance(2, 5, 2), {
    used: 2,
    queued: 2,
    remaining: 1,
    max: 5,
    canQueueMore: true,
  });
  assert.deepEqual(computeSubAllowance(3, 5, 2), {
    used: 3,
    queued: 2,
    remaining: 0,
    max: 5,
    canQueueMore: false,
  });
  // Clamps oversized queued or negative inputs safely
  assert.deepEqual(computeSubAllowance(4, 5, 9), {
    used: 4,
    queued: 1,
    remaining: 0,
    max: 5,
    canQueueMore: false,
  });
});

test("structured instruction rails group phases cleanly and flag active custom instructions", () => {
  const ipDefault = structuredInPossession(BASE_INSTRUCTIONS);
  assert.deepEqual(
    ipDefault.map((g) => g.title),
    ["PACE & SHAPE", "BUILD-UP", "FINAL THIRD"],
  );
  assert.equal(countActiveRailItems(ipDefault), 0);

  const ipCustom = structuredInPossession({
    ...BASE_INSTRUCTIONS,
    tempo: 85,
    directness: 25,
    build_up: "play_through",
    patience: "work_into_box",
  });
  assert.equal(countActiveRailItems(ipCustom), 4);

  const oopCustom = structuredOutOfPossession({
    ...BASE_INSTRUCTIONS,
    engagement: 82,
    pressing: 80,
    on_loss: "counter_press",
    prevent_short_gk: true,
    line_height: 76,
  });
  assert.deepEqual(
    oopCustom.map((g) => g.title),
    ["PRESSING", "DEFENSIVE LINE & BOX"],
  );
  assert.equal(countActiveRailItems(oopCustom), 5);

  const transCustom = structuredTransition({
    ...BASE_INSTRUCTIONS,
    on_win: "counter",
    gk_speed: "quickly",
  });
  assert.deepEqual(
    transCustom.map((g) => g.title),
    ["ON TURNOVER", "GK DISTRIBUTION"],
  );
  assert.equal(countActiveRailItems(transCustom), 2);
});
