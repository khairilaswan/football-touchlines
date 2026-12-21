import test from "node:test";
import assert from "node:assert/strict";
import {
  computeNpcLookYaw,
  createManagerGestureState,
  createTrespassTracker,
  evaluateManagerZone,
  stepManagerGesture,
  stepTrespassTracker,
  technicalAreaBounds,
  triggerManagerGesture,
} from "./touchlinePresence";
import { createCameraControlInput, createManagerRigState, stepManagerRig } from "./cameras";

test("technicalAreaBounds matches pitch markings for both home and away sides", () => {
  const home = technicalAreaBounds(105, 68, 0);
  const away = technicalAreaBounds(105, 68, 1);

  assert.equal(home.minX, 37.5);
  assert.equal(home.maxX, 48.5);
  assert.equal(home.minZ, 69);
  assert.equal(home.maxZ, 72.4);

  assert.equal(away.minX, 56.5);
  assert.equal(away.maxX, 67.5);
  assert.equal(away.minZ, 69);
  assert.equal(away.maxZ, 72.4);
});

test("evaluateManagerZone classifies technical area, touchline edge, straying, and rival box", () => {
  // Home manager (side 0) standing at dugout center (43, 70.47)
  const inside = evaluateManagerZone(43, 70.47, 105, 68, 0);
  assert.equal(inside.zone, "technical_area");
  assert.equal(inside.warning, null);

  // Right on the chalk touchline in front of home technical area
  const edge = evaluateManagerZone(43, 68.55, 105, 68, 0);
  assert.equal(edge.zone, "touchline_edge");
  assert.equal(edge.warning, null);

  // Strayed toward halfway line (x = 52.5)
  const straying = evaluateManagerZone(52.5, 70.5, 105, 68, 0);
  assert.equal(straying.zone, "straying");
  assert.ok(straying.warning && straying.warning.includes("Fourth Official"));

  // Walked all the way into the away manager's technical area (x = 62)
  const rival = evaluateManagerZone(62, 70.5, 105, 68, 0);
  assert.equal(rival.zone, "rival_zone");
  assert.ok(rival.warning && rival.warning.includes("immediately"));
});

test("stepTrespassTracker escalates rival box trespass with cooldown and decays cleanly in own box", () => {
  const tracker = createTrespassTracker();

  // Lingering inside rival box triggers official escalation around 2.8s
  let escalated = false;
  let nowSec = 10;
  for (let i = 0; i < 30; i++) {
    nowSec += 0.12;
    const ev = stepTrespassTracker(tracker, "rival_zone", 0.12, nowSec);
    if (ev.shouldEscalateOfficial) {
      escalated = true;
      assert.ok(ev.callout);
      break;
    }
  }
  assert.equal(escalated, true);
  assert.equal(tracker.warnCount, 1);

  // Immediately continuing in rival box should respect 12s cooldown (no spam)
  const nextImmediate = stepTrespassTracker(tracker, "rival_zone", 0.12, nowSec + 0.12);
  assert.equal(nextImmediate.shouldEscalateOfficial, false);
  assert.equal(nextImmediate.callout, null);

  // Returning to technical area decays outside/rival timers back to 0
  for (let i = 0; i < 30; i++) {
    stepTrespassTracker(tracker, "technical_area", 0.15, nowSec + 2 + i * 0.15);
  }
  assert.equal(tracker.outsideSeconds, 0);
  assert.equal(tracker.rivalSeconds, 0);
});

test("computeNpcLookYaw turns touchline NPC heads toward a nearby manager", () => {
  // Ball is straight ahead at (52.5, 34), Fourth Official is at (52.5, 70.85)
  const watchBallOnly = computeNpcLookYaw(52.5, 70.85, 52.5, 34, null);
  assert.ok(Math.abs(watchBallOnly) < 0.05);

  // Manager walks up 3m to the left of the Fourth Official (49.5, 70.5)
  const watchNearbyMgr = computeNpcLookYaw(52.5, 70.85, 52.5, 34, { x: 49.5, z: 70.5 }, 9.5);
  assert.ok(watchNearbyMgr > 0.45, `expected positive head-turn toward manager, got ${watchNearbyMgr}`);

  // Manager far away (x = 20) does not distract unless forceTrackManager is true
  const farIgnored = computeNpcLookYaw(52.5, 70.85, 52.5, 34, { x: 20, z: 70.5 }, 9.5, false);
  assert.equal(farIgnored, watchBallOnly);
  const farTracked = computeNpcLookYaw(52.5, 70.85, 52.5, 34, { x: 20, z: 70.5 }, 9.5, true);
  assert.ok(Math.abs(farTracked - watchBallOnly) > 0.5);
});

test("manager binoculars toggle and touchline shout gestures modulate FOV and pitch smoothly", () => {
  const gesture = createManagerGestureState();
  triggerManagerGesture(gesture, "demand_more");
  stepManagerGesture(gesture, 0.15);
  assert.equal(gesture.active, true);
  assert.ok(gesture.fovOffset < -0.5);

  // Completes cleanly back to zero offset
  for (let i = 0; i < 15; i++) stepManagerGesture(gesture, 0.06);
  assert.equal(gesture.active, false);
  assert.equal(gesture.fovOffset, 0);
  assert.equal(gesture.pitchOffset, 0);

  // Binoculars smoothly zoom ManagerRigState FOV down toward 20 deg and restore on exit
  const rig = createManagerRigState();
  const ctrl = createCameraControlInput();
  stepManagerRig(rig, ctrl, 105, 68, 0, 52.5, 0, 34, 0.05);
  assert.ok(rig.fov > 50);

  ctrl.binoculars = true;
  for (let i = 0; i < 25; i++) {
    stepManagerRig(rig, ctrl, 105, 68, 0, 52.5, 0, 34, 0.05);
  }
  assert.ok(rig.fov < 22, `expected binoculars zoom near 20 deg, got ${rig.fov}`);

  ctrl.binoculars = false;
  for (let i = 0; i < 25; i++) {
    stepManagerRig(rig, ctrl, 105, 68, 0, 52.5, 0, 34, 0.05);
  }
  assert.ok(rig.fov > 51, `expected FOV restored near 54 deg, got ${rig.fov}`);
});
