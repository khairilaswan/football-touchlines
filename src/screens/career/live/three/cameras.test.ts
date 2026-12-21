import assert from "node:assert/strict";
import test from "node:test";
import * as T from "three";
import {
  aimFromYawPitch,
  CAMERA_GROUPS,
  CAMERA_MODE_MAP,
  CAMERA_MODES,
  CLOSE_GRASS_ANGLES,
  createCameraControlInput,
  createDroneRigState,
  createDynamicDirectorState,
  createManagerRigState,
  farPlaneFor,
  helicopterOrbit,
  resolvePlayerPovSlot,
  selectDynamicLiveAngle,
  stepDroneRig,
  stepManagerRig,
} from "./cameras";
import { selectAngle } from "./director";
import { matchPulse } from "./atmosphere";
import { apertureFor } from "./lens";

test("all requested camera modes are registered with valid groups and unique ids", () => {
  const expected = [
    "director",
    "broadcast",
    "reverseBroadcast",
    "coOp",
    "aerial",
    "touchline",
    "goalLine",
    "end",
    "behindKeeper",
    "managerPov",
    "dugoutSeat",
    "playerPov",
    "follow",
    "ballCam",
    "refCam",
    "fanPov",
    "spidercam",
    "helicopter",
    "blimp",
    "cornerJib",
    "goalNet",
    "freeDrone",
  ];
  const ids = CAMERA_MODES.map((m) => m.id);
  assert.equal(new Set(ids).size, ids.length, "camera ids must be unique");
  for (const id of expected) {
    assert.ok(ids.includes(id as (typeof ids)[number]), `missing camera mode: ${id}`);
  }
  const groupIds = new Set(CAMERA_GROUPS.map((g) => g.id));
  for (const mode of CAMERA_MODES) {
    assert.ok(groupIds.has(mode.group), `invalid group for ${mode.id}`);
    assert.equal(CAMERA_MODE_MAP[mode.id].label, mode.label);
  }
  assert.ok(farPlaneFor("helicopter") >= 700);
  assert.ok(farPlaneFor("blimp") >= 700);
  assert.ok(farPlaneFor("freeDrone") >= 700);
  assert.ok(CLOSE_GRASS_ANGLES.has("managerPov"));
  assert.ok(CLOSE_GRASS_ANGLES.has("playerPov"));
  assert.ok(CLOSE_GRASS_ANGLES.has("ballCam"));
  assert.equal(apertureFor("managerPov"), 0);
  assert.equal(apertureFor("playerPov"), 0);
  assert.equal(apertureFor("ballCam"), 0);
  assert.ok(apertureFor("dugoutSeat") > 0);
});

test("Manager POV responds to WASD, Shift, mouse look, scroll zoom, auto-track, clamping, and reset", () => {
  const L = 105;
  const W = 68;
  const state = createManagerRigState();
  const ctrl = createCameraControlInput();

  // Initial spawn in home technical area facing the ball
  stepManagerRig(state, ctrl, L, W, 0, 52.5, 0, 34, 0.016);
  assert.equal(state.initialized, true);
  assert.ok(Math.abs(state.x - (L / 2 - 9.5)) < 1, "spawns in home technical area");
  assert.ok(state.z > W && state.z < W + 6.5, "spawns on touchline apron");
  const startX = state.x;
  const startYaw = state.yaw;

  // Mouse look turns yaw and pitches within safe bounds
  ctrl.lookDeltaX = 120;
  ctrl.lookDeltaY = -80;
  stepManagerRig(state, ctrl, L, W, 0, 52.5, 0, 34, 0.016);
  assert.equal(state.manualLookActive, true);
  assert.notEqual(state.yaw, startYaw);
  assert.ok(state.pitch > -0.78 && state.pitch <= 0.82);

  // Scroll zoom narrows FOV within bounds
  ctrl.lookDeltaX = 0;
  ctrl.lookDeltaY = 0;
  ctrl.zoomDelta = -400;
  stepManagerRig(state, ctrl, L, W, 0, 52.5, 0, 34, 0.016);
  assert.ok(state.fov < 54 && state.fov >= 22);

  // WASD movement moves along touchline and stays clamped to apron bounds
  ctrl.zoomDelta = 0;
  ctrl.right = 1;
  ctrl.sprint = true;
  for (let i = 0; i < 15; i++) {
    stepManagerRig(state, ctrl, L, W, 0, 52.5, 0, 34, 0.05);
  }
  assert.ok(Math.abs(state.x - startX) > 1.5, "manager walks along sideline");
  assert.ok(state.x >= 2.5 && state.x <= L - 2.5);
  assert.ok(state.z >= W + 0.45 && state.z <= W + 3.55);

  // Reset snaps manager back to technical area
  ctrl.right = 0;
  ctrl.resetToken++;
  stepManagerRig(state, ctrl, L, W, 0, 52.5, 0, 34, 0.016);
  assert.ok(Math.abs(state.x - startX) < 0.01);
  assert.equal(state.fov, 54);
  assert.equal(state.manualLookActive, false);
});

test("Free Drone flies in 3D with WASD + Q/E + mouse look and clamps altitude", () => {
  const L = 105;
  const W = 68;
  const state = createDroneRigState();
  const ctrl = createCameraControlInput();

  stepDroneRig(state, ctrl, L, W, 0.016);
  const startY = state.y;
  const startZ = state.z;

  ctrl.forward = 1;
  ctrl.up = 1;
  ctrl.sprint = true;
  stepDroneRig(state, ctrl, L, W, 0.1);
  assert.ok(state.z < startZ, "forward moves into pitch (-Z)");
  assert.ok(state.y > startY - 3 && state.y <= 160);

  // Pitch and altitude clamp cleanly
  ctrl.lookDeltaY = 99999;
  ctrl.up = -1;
  for (let i = 0; i < 40; i++) stepDroneRig(state, ctrl, L, W, 0.1);
  assert.ok(state.y >= 1.1 && state.y <= 160);
  assert.ok(state.pitch >= -1.48 && state.pitch <= 0.85);

  const aim = aimFromYawPitch(state.x, state.y, state.z, state.yaw, state.pitch, new T.Vector3());
  assert.ok(Number.isFinite(aim.x) && Number.isFinite(aim.y) && Number.isFinite(aim.z));
});

test("Player POV resolves manual slot, focus actor, ball carrier, or nearest player cleanly", () => {
  const coords = Array.from({ length: 22 }, (_, i) => ({ xm: i * 4, ym: 34 }));
  const slots = Array.from({ length: 22 }, (_, i) => 100 + i);
  const frame = { slots, coords, bm: 41, bym: 34, carrierIdx: 7 };

  assert.equal(resolvePlayerPovSlot(frame, null), 7, "defaults to ball carrier");
  assert.equal(resolvePlayerPovSlot(frame, null, 112), 12, "honours focus actor");
  assert.equal(resolvePlayerPovSlot(frame, 3, 112), 3, "manual override takes precedence");
  assert.equal(resolvePlayerPovSlot(frame, -1), 21, "negative manual slot wraps cleanly");
  assert.equal(resolvePlayerPovSlot({ ...frame, carrierIdx: -1 }, null), 10, "falls back to nearest player");
});

test("Helicopter orbit stays clear of the stadium bowl and yields finite coordinates", () => {
  const L = 105;
  const W = 68;
  for (let t = 0; t < 50; t += 5) {
    const o = helicopterOrbit(L, W, t, 52.5, 34);
    assert.ok(o.y >= 70 && o.y <= 85, "high elevation above stadium roofs");
    const distCenter = Math.hypot(o.x - L / 2, o.z - W / 2);
    assert.ok(distCenter > 50, "orbits cleanly around stadium rim");
    assert.ok(Number.isFinite(o.aimX) && Number.isFinite(o.aimZ));
  }
});

test("Dynamic TV live director cuts on set pieces, breakaways, and respects hold hysteresis", () => {
  const state = createDynamicDirectorState();
  const baseFrame = { bm: 52.5, bym: 34, bz: 0, L: 105, W: 68, viewFrame: 100, fps: 10 };
  const pulse = matchPulse([], 100, 10, 1);

  // Corner immediately cuts to cornerJib
  assert.equal(
    selectDynamicLiveAngle(state, baseFrame, pulse, { setPiece: "corner", recentCardEv: undefined }, 2, true),
    "cornerJib",
  );

  // When corner is cleared into midfield right away, cornerJib releases immediately without waiting 3.6s
  assert.equal(
    selectDynamicLiveAngle(
      state,
      { ...baseFrame, bm: 52.5, viewFrame: 105 },
      pulse,
      { setPiece: null, recentCardEv: undefined },
      6,
      true,
    ),
    "broadcast",
  );

  // Penalty cuts to goalNet
  assert.equal(
    selectDynamicLiveAngle(state, { ...baseFrame, viewFrame: 110 }, pulse, { setPiece: "penalty", recentCardEv: undefined }, 1, true),
    "goalNet",
  );

  // Fast midfield breakaway after hold window cuts to spidercam
  assert.equal(
    selectDynamicLiveAngle(
      state,
      { ...baseFrame, bm: 48, viewFrame: 180 },
      pulse,
      { setPiece: null, recentCardEv: undefined },
      18,
      true,
    ),
    "spidercam",
  );

  // Hysteresis holds spidercam 1s later even if ball slows
  assert.equal(
    selectDynamicLiveAngle(
      state,
      { ...baseFrame, bm: 50, viewFrame: 190 },
      pulse,
      { setPiece: null, recentCardEv: undefined },
      5,
      true,
    ),
    "spidercam",
  );

  // After hold window expires in calm midfield play, returns to broadcast anchor
  assert.equal(
    selectDynamicLiveAngle(
      state,
      { ...baseFrame, bm: 50, viewFrame: 240 },
      pulse,
      { setPiece: null, recentCardEv: undefined },
      5,
      true,
    ),
    "broadcast",
  );

  // Direct camera modes remain untouched in selectAngle
  assert.equal(selectAngle("managerPov", baseFrame, pulse, {}, true), "managerPov");
  assert.equal(selectAngle("playerPov", baseFrame, pulse, {}, true), "playerPov");
  assert.equal(selectAngle("ballCam", baseFrame, pulse, {}, true), "ballCam");
  assert.equal(selectAngle("helicopter", baseFrame, pulse, {}, true), "helicopter");
});
