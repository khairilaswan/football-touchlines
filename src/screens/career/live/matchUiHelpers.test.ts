import test from "node:test";
import assert from "node:assert/strict";
import {
  computeLiveHighWater,
  computeSubAllowance,
  computeTimelineExtent,
  countActiveOverlays,
  decodeTouchlineDragText,
  encodeTouchlineDragText,
  evaluateLiveSlotFit,
  formatQueuedTouchlineSummary,
  isBehindLiveEdge,
  normalizeTouchTab,
  queueSubPair,
  resolveTouchlineDrop,
  shouldBufferMatchFrames,
  swapPitchAssignment,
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
  blockLabels: false,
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

test("countActiveOverlays returns 0 for defaults and counts non-default camera/overlay toggles including blockLabels", () => {
  assert.equal(countActiveOverlays(DEFAULT_OVERLAYS), 0);
  assert.equal(countActiveOverlays({ ...DEFAULT_OVERLAYS, blockLabels: true }), 0);
  assert.equal(countActiveOverlays({ ...DEFAULT_OVERLAYS, blockView: "both", blockLabels: false }), 1);
  assert.equal(countActiveOverlays({ ...DEFAULT_OVERLAYS, blockView: "both", blockLabels: true }), 2);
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

test("shouldBufferMatchFrames blocks match stepping while preMatch is active and resumes once kicked off", () => {
  const base = {
    preMatch: true,
    engineDone: false,
    breakAt: null,
    incidentActive: false,
    hasError: false,
    frameCount: 0,
    frame: 0,
    fps: 10,
    speed: 1,
  };
  assert.equal(shouldBufferMatchFrames(base), false);
  assert.equal(shouldBufferMatchFrames({ ...base, preMatch: false }), true);
  assert.equal(shouldBufferMatchFrames({ ...base, preMatch: false, frameCount: 120, frame: 0 }), false);
  assert.equal(shouldBufferMatchFrames({ ...base, preMatch: false, breakAt: 50 }), false);
  assert.equal(shouldBufferMatchFrames({ ...base, preMatch: false, incidentActive: true }), false);
  assert.equal(shouldBufferMatchFrames({ ...base, preMatch: false, engineDone: true }), false);
  assert.equal(shouldBufferMatchFrames({ ...base, preMatch: false, hasError: true }), false);
  // Highlight Mode lookaheadSec extends the buffer window ahead of the playhead.
  assert.equal(
    shouldBufferMatchFrames({ ...base, preMatch: false, frameCount: 300, frame: 0, lookaheadSec: 62 }),
    true,
  );
  assert.equal(
    shouldBufferMatchFrames({ ...base, preMatch: false, frameCount: 650, frame: 0, lookaheadSec: 62 }),
    false,
  );
  // pauseAhead stops expanding the lookahead during an active 1x highlight once a small margin is buffered.
  assert.equal(
    shouldBufferMatchFrames({ ...base, preMatch: false, frameCount: 150, frame: 50, lookaheadSec: 62, pauseAhead: true }),
    false,
  );
  assert.equal(
    shouldBufferMatchFrames({ ...base, preMatch: false, frameCount: 60, frame: 50, lookaheadSec: 62, pauseAhead: true }),
    true,
  );
});

test("live-edge high-water helpers preserve timeline span on rewind and detect behind-live cleanly", () => {
  // Advances monotonically with playback, never exceeds buffered frameCount - 1
  const atSixMin = computeLiveHighWater(0, 3600, 4200);
  assert.equal(atSixMin, 3600);
  // Dragging backward to 1' (600) preserves the 6' (3600) high-water mark
  const afterRewind = computeLiveHighWater(atSixMin, 600, 4200);
  assert.equal(afterRewind, 3600);
  // Timeline extent stays at 6' (3601) — never shrinks to 1' and never reveals the 4200 lookahead
  assert.equal(computeTimelineExtent(afterRewind, 4200), 3601);
  // Behind-live triggers when scrubbed back > 1.5s, and clears once back within 1.5s of live
  assert.equal(isBehindLiveEdge(600, afterRewind, 10), true);
  assert.equal(isBehindLiveEdge(3580, afterRewind, 10), true);
  assert.equal(isBehindLiveEdge(3590, afterRewind, 10), false);
  assert.equal(isBehindLiveEdge(3600, afterRewind, 10), false);
});

test("swapPitchAssignment swaps two slots immutably and ignores out-of-bounds or identical indices", () => {
  const initial = [10, 20, 30, 40];
  const swapped = swapPitchAssignment(initial, 0, 3);
  assert.deepEqual(swapped, [40, 20, 30, 10]);
  assert.deepEqual(initial, [10, 20, 30, 40]);
  assert.equal(swapPitchAssignment(initial, 1, 1), initial);
  assert.equal(swapPitchAssignment(initial, -1, 2), initial);
  assert.equal(swapPitchAssignment(initial, 0, 99), initial);
});

test("queueSubPair queues new subs, replaces an existing off-player sub without extra cost, and respects caps", () => {
  const r1 = queueSubPair([], 101, 201, true);
  assert.equal(r1.changed, true);
  assert.deepEqual(r1.pairs, [[101, 201]]);

  const rDup = queueSubPair(r1.pairs, 102, 201, true);
  assert.equal(rDup.changed, false);

  const rReplace = queueSubPair(r1.pairs, 101, 202, false);
  assert.equal(rReplace.changed, true);
  assert.deepEqual(rReplace.pairs, [[101, 202]]);

  const rFull = queueSubPair(rReplace.pairs, 103, 203, false);
  assert.equal(rFull.changed, false);
  assert.equal(rFull.reason, "No substitutions remaining.");
});

test("normalizeTouchTab routes Tactics and Substitutions into unified V4 tactics tab while preserving talk/plan/analysis", () => {
  assert.equal(normalizeTouchTab("tactics", true), "tactics");
  assert.equal(normalizeTouchTab("subs", true), "tactics");
  assert.equal(normalizeTouchTab("subs", false), "tactics");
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

test("evaluateLiveSlotFit distinguishes natural, cover, makeshift, and GK/out-of-role mismatches", () => {
  assert.equal(evaluateLiveSlotFit("CM", "CM").tier, "natural");
  assert.equal(evaluateLiveSlotFit("CM", "DM").tier, "accomplished");
  assert.equal(evaluateLiveSlotFit("AM", "ST").tier, "makeshift");
  assert.equal(evaluateLiveSlotFit("ST", "GK").tier, "mismatch");
  assert.equal(evaluateLiveSlotFit("GK", "CB").tier, "mismatch");
  assert.equal(evaluateLiveSlotFit("ST", "CB").tier, "mismatch");
});

test("formatQueuedTouchlineSummary builds concise status text for unified footer", () => {
  assert.equal(
    formatQueuedTouchlineSummary({ subs: 0, shapeChanged: false, roleEdits: 0, instrChanged: false }),
    "All live tactics synced with the pitch",
  );
  assert.equal(
    formatQueuedTouchlineSummary({ subs: 1, shapeChanged: false, roleEdits: 1, instrChanged: true }),
    "1 sub · 1 role · instructions queued",
  );
  assert.equal(
    formatQueuedTouchlineSummary({ subs: 2, shapeChanged: true, roleEdits: 0, instrChanged: false }),
    "2 subs · shape queued",
  );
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

test("touchline drag payload encoding and decoding round-trips slot and bench sources cleanly", () => {
  const slotSrc = { kind: "slot" as const, index: 7, playerId: 107 };
  assert.equal(encodeTouchlineDragText(slotSrc), "slot:7:107");
  assert.deepEqual(decodeTouchlineDragText("slot:7:107"), slotSrc);

  const benchSrc = { kind: "bench" as const, id: 202 };
  assert.equal(encodeTouchlineDragText(benchSrc), "bench:202");
  assert.deepEqual(decodeTouchlineDragText("bench:202"), benchSrc);

  assert.equal(decodeTouchlineDragText(""), null);
  assert.equal(decodeTouchlineDragText("slot:-1:10"), null);
  assert.equal(decodeTouchlineDragText("slot:abc:10"), null);
  assert.equal(decodeTouchlineDragText("unknown:1"), null);
});

test("resolveTouchlineDrop handles swaps and bidirectional bench substitutions while rejecting invalid drops", () => {
  // Starter -> Starter swap (pitch <-> pitch, XI <-> XI, pitch <-> XI)
  assert.deepEqual(
    resolveTouchlineDrop({ kind: "slot", index: 7, playerId: 107 }, { kind: "slot", index: 8, playerId: 108 }),
    { kind: "swap", fromIndex: 7, toIndex: 8 },
  );
  // Same slot is a no-op
  assert.equal(
    resolveTouchlineDrop({ kind: "slot", index: 7, playerId: 107 }, { kind: "slot", index: 7, playerId: 107 }),
    null,
  );
  // Bench -> Starter queues sub
  assert.deepEqual(
    resolveTouchlineDrop({ kind: "bench", id: 202 }, { kind: "slot", index: 10, playerId: 111 }),
    { kind: "sub", offId: 111, onId: 202 },
  );
  // Bench -> Empty slot is a no-op
  assert.equal(
    resolveTouchlineDrop({ kind: "bench", id: 202 }, { kind: "slot", index: 10, playerId: null }),
    null,
  );
  // Starter -> Bench queues sub in reverse direction
  assert.deepEqual(
    resolveTouchlineDrop({ kind: "slot", index: 4, playerId: 105 }, { kind: "bench", id: 204 }),
    { kind: "sub", offId: 105, onId: 204 },
  );
  // Bench -> Bench is a no-op
  assert.equal(
    resolveTouchlineDrop({ kind: "bench", id: 202 }, { kind: "bench", id: 204 }),
    null,
  );
  // Null source is a no-op
  assert.equal(resolveTouchlineDrop(null, { kind: "slot", index: 0, playerId: 101 }), null);
});

