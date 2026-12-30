import { touchline as audioPosition } from "../../../../voice/stadiumAcoustics";
import { selectAngle, followSlot, lead, specialShot, huddlePose, type Angle, type CameraMode } from "./director";
import {
  aimFromYawPitch,
  CLOSE_GRASS_ANGLES,
  createCameraControlInput,
  createDroneRigState,
  createDynamicDirectorState,
  createManagerRigState,
  createPlayerPovState,
  farPlaneFor,
  helicopterOrbit,
  resolvePlayerPovSlot,
  stepDroneRig,
  stepManagerRig,
  type CameraControlInput,
  type HiddenRigTargets,
} from "./cameras";
import { drawBroadcast } from "./television";
export type { CameraMode } from "./director";
import { matchPulse } from "./atmosphere";
import { touchline } from "./touchline";
import { dugoutPropPositions } from "./dugoutProps";
import { buildMatchInteractables, findFocusedInteractable, type FocusedInteractable } from "./managerInteract";
import { evaluateManagerZone, type ManagerZoneStatus } from "./touchlinePresence";
import { ballResponse } from "../impacts";
import * as T from "three";
import { daylight } from "./daylight";
import { broadcastLens, gradeFor, mixGrades } from "./lens";
import type { LiveStart, MatchEvent, PlayedMatch } from "../../../../types";
import type { MatchActors, MatchFrame, Pitch } from "../matchFrame";
import { resolveAwayKit } from "../kitColors";
import { buildPitch, ballMesh } from "./pitch";
import { shirtFronts } from "./brand";
import { loadBrands } from "./brandArt";
import { buildStands, masts } from "./stands";
import { standFinish } from "./standSurfaces";
import { loadStadiumModel, mountStadiumModel } from "./stadiumModel";
import { buildPlayers } from "./players";
import { drawOverlays, heatLayer, type ViewOptions } from "./overlays";
import { loadStadiumArt } from "./art";
import { loadAthlete, type AthleteArt } from "./athleteModel";
import { NEAR_SHADOWS, lights } from "./lighting";
import { minuteParts } from "../presentation";
import { WALKOUT_LINEUP_END } from "../walkoutBeats";
import { beforeKickOff } from "./walkout";
import { captains } from "./coldWear";
import { presets, PlayClock, ResolutionGovernor, pixelRatio, type Quality } from "./quality";
import { randomStream, texture } from "./surfaces";

const clamp = T.MathUtils.clamp;

const _aim = new T.Vector3();
const _focus = new T.Vector3();
const _headPos = new T.Vector3();
const _desiredPos = new T.Vector3();
const _up = new T.Vector3(0, 1, 0);

function cameraOperator(camera: T.PerspectiveCamera) {
  const target = new T.Vector3();
  const smoothPos = new T.Vector3();
  let previous: Angle | undefined;
  let end = 0,
    cornerZ = 0,
    spanNow = 44,
    direction = 1,
    ballDirX = 1,
    ballDirZ = 0,
    spiderSide = 1,
    refBob = 0;
  const managerState = createManagerRigState();
  const droneState = createDroneRigState();
  const playerPovState = createPlayerPovState();
  const defaultCtrl = createCameraControlInput();

  return (
    mode: Angle,
    f: MatchFrame,
    actors: MatchActors,
    models: T.SkinnedMesh[],
    aspect: number,
    dt: number,
    realDt: number,
    wallTime: number,
    automatic: boolean,
    opts: ViewOptions,
    ctrl: CameraControlInput = defaultCtrl,
  ): { distance: number; hidden: HiddenRigTargets; povSlot: number; managerPos?: { x: number; z: number; yaw: number } } => {
    const { L, W, bm, bym, bz } = f;
    const hidden: HiddenRigTargets = { hideCoachSide: null, hidePlayerSlot: null };
    let povSlot = -1;
    let managerPos: { x: number; z: number; yaw: number } | undefined;

    // Smooth a short window of the recorded track. Ignore resets (e.g. a
    // kick-off after a goal) so that the lens never pans across a cut.
    _focus.set(bm, 0.86 + bz * 0.34, bym);
    let sum = 1;
    for (let k = f.f0 - 2; k <= f.f0 + (automatic ? 0 : 3); k++) {
      if (k < 0 || k >= f.total) continue;
      const x = f.fx(f.at(k, 0) / 10),
        z = f.fy(f.at(k, 1) / 10);
      if (Math.hypot(x - bm, z - bym) > 10) continue;
      const weight = Math.max(0, 1 - Math.abs(k - f.viewFrame) / 3);
      _focus.x += x * weight;
      _focus.z += z * weight;
      sum += weight;
    }
    _focus.x /= sum;
    _focus.z /= sum;

    const ahead = lead(f);
    const close = mode === "touchline";
    let requested = 44;
    if (automatic && mode === "broadcast") {
      _focus.x = clamp(_focus.x + ahead.x, -1, L + 1);
      _focus.z = clamp(_focus.z + ahead.z, -1, W + 1);
      requested = clamp(31 + Math.min(bm, L - bm) * 0.26 + ahead.speed * 0.56, 32, 53);
    }

    const reset = previous !== mode || dt < 0;
    const stepDt = dt > 0 ? dt : clamp(realDt, 0.001, 0.08);
    spanNow = reset ? requested : spanNow + (requested - spanNow) * (1 - Math.exp(-stepDt * 2.2));

    // Track smoothed horizontal ball direction for Ball Cam & Spidercam
    if (ahead.speed > 1.2) {
      const mag = Math.hypot(ahead.x, ahead.z);
      if (mag > 0.01) {
        const nx = ahead.x / mag;
        const nz = ahead.z / mag;
        const dirAlpha = reset ? 1 : 1 - Math.exp(-stepDt * 3.8);
        ballDirX += (nx - ballDirX) * dirAlpha;
        ballDirZ += (nz - ballDirZ) * dirAlpha;
        const bMag = Math.hypot(ballDirX, ballDirZ);
        if (bMag > 0.001) {
          ballDirX /= bMag;
          ballDirZ /= bMag;
        }
      }
    }

    if (mode === "follow") {
      const i = followSlot(f, opts.focus?.actor_id);
      const player = f.coords[i];
      if (player) {
        _focus.set(player.xm, 1.13, player.ym);
        const facing = player.team === Number(f.flip) ? 1 : -1;
        direction = reset ? facing : direction + (facing - direction) * (1 - Math.exp(-stepDt * 3));
      }
    }

    if (reset || bm < L * 0.38 || bm > L * 0.62) end = bm > L / 2 ? L : 0;
    if (reset || bym < W * 0.32 || bym > W * 0.68) cornerZ = bym > W / 2 ? W : 0;

    const alpha = 1 - Math.exp(-stepDt * (close || mode === "ballCam" ? 10 : 5.6));
    if (previous !== mode || dt < 0 || target.distanceTo(_focus) > 22) target.copy(_focus);
    else target.lerp(_focus, alpha);

    // Update far plane when switching between wide exterior and interior cameras
    const desiredFar = farPlaneFor(mode);
    if (camera.far !== desiredFar) camera.far = desiredFar;
    camera.up.copy(_up);
    camera.aspect = aspect;

    const { x, y, z } = target;
    let vertical = 0;
    let explicitFov: number | null = null;
    let focusDist = 20;

    if (mode === "managerPov") {
      const userSide = opts.side === 1 ? 1 : 0;
      stepManagerRig(managerState, ctrl, L, W, userSide, bm, bz, bym, realDt);
      camera.position.set(managerState.x, managerState.y, managerState.z);
      aimFromYawPitch(
        managerState.x,
        managerState.y,
        managerState.z,
        managerState.yaw,
        managerState.pitch + managerState.gesture.pitchOffset,
        _aim,
        24,
      );
      camera.lookAt(_aim);
      explicitFov = managerState.fov;
      focusDist = Math.hypot(bm - managerState.x, bym - managerState.z);
      hidden.hideCoachSide = userSide;
      managerPos = { x: managerState.x, z: managerState.z, yaw: managerState.yaw };
    } else if (mode === "freeDrone") {
      stepDroneRig(droneState, ctrl, L, W, realDt);
      camera.position.set(droneState.x, droneState.y, droneState.z);
      aimFromYawPitch(droneState.x, droneState.y, droneState.z, droneState.yaw, droneState.pitch, _aim, 24);
      camera.lookAt(_aim);
      explicitFov = droneState.fov;
      focusDist = camera.position.distanceTo(target);
    } else if (mode === "playerPov") {
      const slot = resolvePlayerPovSlot(f, ctrl.playerSlotOffset, opts.focus?.actor_id);
      povSlot = slot;
      if (ctrl.resetToken !== playerPovState.lastResetToken || previous !== "playerPov") {
        playerPovState.glanceYaw = 0;
        playerPovState.glancePitch = -0.05;
        playerPovState.lastResetToken = ctrl.resetToken;
      }
      if (Math.abs(ctrl.lookDeltaX) > 1e-6 || Math.abs(ctrl.lookDeltaY) > 1e-6) {
        playerPovState.glanceYaw = clamp(playerPovState.glanceYaw + ctrl.lookDeltaX * 0.0038, -1.35, 1.35);
        playerPovState.glancePitch = clamp(playerPovState.glancePitch - ctrl.lookDeltaY * 0.0032, -0.55, 0.55);
      } else if (!ctrl.isLooking) {
        // Gently ease glance back toward forward only after user releases mouse drag
        playerPovState.glanceYaw *= Math.exp(-realDt * 1.4);
        playerPovState.glancePitch += (-0.05 - playerPovState.glancePitch) * (1 - Math.exp(-realDt * 1.8));
      }
      const p = slot >= 0 ? f.coords[slot] : null;
      if (p && slot >= 0) {
        hidden.hidePlayerSlot = slot;
        const mesh = models[slot];
        if (mesh && mesh.skeleton.bones[2]) {
          mesh.skeleton.bones[0].updateMatrixWorld(true);
          _headPos.setFromMatrixPosition(mesh.skeleton.bones[2].matrixWorld);
          _headPos.y = Math.max(1.42, _headPos.y + 0.08);
        } else {
          _headPos.set(p.xm, 1.68, p.ym);
        }
        // Blend player body heading with ball bearing so POV always feels natural on the pitch
        const toBallYaw = Math.atan2(bm - p.xm, -(bym - p.ym));
        const bodyYaw = Math.atan2(Math.cos(p.angle), -Math.sin(p.angle));
        const distBall = Math.hypot(bm - p.xm, bym - p.ym);
        const ballBlend = distBall < 2.2 ? 0.55 : 0.78;
        const diff = Math.atan2(Math.sin(toBallYaw - bodyYaw), Math.cos(toBallYaw - bodyYaw));
        const baseYaw = bodyYaw + diff * ballBlend;
        if (!playerPovState.initialized || playerPovState.lastSlot !== slot || previous !== "playerPov") {
          playerPovState.smoothYaw = baseYaw;
          playerPovState.initialized = true;
          playerPovState.lastSlot = slot;
        } else {
          const yDiff = Math.atan2(Math.sin(baseYaw - playerPovState.smoothYaw), Math.cos(baseYaw - playerPovState.smoothYaw));
          playerPovState.smoothYaw += yDiff * (1 - Math.exp(-stepDt * 7.5));
        }
        const finalYaw = playerPovState.smoothYaw + playerPovState.glanceYaw;
        const ballPitch = clamp(Math.atan2(bz + 0.55 - _headPos.y, Math.max(1.8, distBall)), -0.35, 0.35);
        const finalPitch = clamp(ballPitch * 0.55 + playerPovState.glancePitch, -0.58, 0.58);
        // Offset eye slightly forward so helmet/collar never clips near plane
        const eyeX = _headPos.x + Math.sin(finalYaw) * 0.14;
        const eyeY = _headPos.y;
        const eyeZ = _headPos.z - Math.cos(finalYaw) * 0.14;
        camera.position.set(eyeX, eyeY, eyeZ);
        aimFromYawPitch(eyeX, eyeY, eyeZ, finalYaw, finalPitch, _aim, 18);
        camera.lookAt(_aim);
        explicitFov = 68;
        focusDist = Math.max(2, distBall);
      } else {
        camera.position.set(L * 0.5, 1.72, W * 0.5);
        camera.lookAt(x, y, z);
        explicitFov = 66;
        focusDist = camera.position.distanceTo(target);
      }
    } else if (mode === "ballCam") {
      const distBack = 2.45 + clamp(bz * 0.25, 0, 2.2);
      const lift = Math.max(0.78, 0.92 + bz * 0.62);
      _desiredPos.set(
        clamp(bm - ballDirX * distBack, -3.5, L + 3.5),
        lift,
        clamp(bym - ballDirZ * distBack, -3.5, W + 3.5),
      );
      if (reset || smoothPos.distanceTo(_desiredPos) > 18) smoothPos.copy(_desiredPos);
      else smoothPos.lerp(_desiredPos, 1 - Math.exp(-stepDt * 8.5));
      camera.position.copy(smoothPos);
      _aim.set(bm + ballDirX * 3.8, Math.max(0.45, bz + 0.42), bym + ballDirZ * 3.8);
      camera.lookAt(_aim);
      explicitFov = 62;
      focusDist = Math.max(1.5, camera.position.distanceTo(_focus.set(bm, bz + 0.12, bym)));
    } else if (mode === "refCam") {
      hidden.hidePlayerSlot = 22;
      const o = actors.officials;
      const refMesh = models[22];
      let rx = o.refX,
        rz = o.refY,
        ry = 1.5;
      if (refMesh && refMesh.skeleton.bones[2]) {
        refMesh.skeleton.bones[0].updateMatrixWorld(true);
        _headPos.setFromMatrixPosition(refMesh.skeleton.bones[2].matrixWorld);
        rx = _headPos.x;
        rz = _headPos.z;
        ry = Math.max(1.38, _headPos.y + 0.08);
      } else {
        refBob += stepDt * 7.5;
        ry = 1.48 + Math.sin(refBob) * 0.03;
      }
      const dx = x - rx;
      const dz = z - rz;
      const d = Math.max(0.5, Math.hypot(dx, dz));
      camera.position.set(rx + (dx / d) * 0.18, ry, rz + (dz / d) * 0.18);
      camera.lookAt(x, Math.max(0.7, y + 0.15), z);
      explicitFov = 64;
      focusDist = d;
    } else if (mode === "dugoutSeat") {
      const userSide = opts.side === 1 ? 1 : 0;
      hidden.hideCoachSide = userSide;
      const seat = dugoutPropPositions(L, W, userSide).managerSeat;
      camera.position.set(seat.x, 1.36, seat.z - 0.14);
      camera.lookAt(x, Math.max(0.85, y), z);
      const distance = camera.position.distanceTo(target);
      const span = clamp(16 + distance * 0.28, 18, 42);
      vertical = 2 * Math.atan(span / (2 * distance * clamp(aspect, 1.16, 2.12)));
      focusDist = distance;
    } else if (mode === "fanPov") {
      const sway = Math.sin(wallTime * 1.9) * 0.06;
      // Row 5 of lower end terrace: inside even the smallest 7-row grounds and well above front railing
      const seatX = -13.0;
      const seatY = 4.55 + Math.sin(wallTime * 3.1) * 0.04;
      const seatZ = W * 0.36 + sway;
      camera.position.set(seatX, seatY, seatZ);
      camera.lookAt(x, Math.max(0.8, y), z);
      const distance = camera.position.distanceTo(target);
      const span = clamp(24 + distance * 0.36, 26, 58);
      vertical = 2 * Math.atan(span / (2 * distance * clamp(aspect, 1.16, 2.12)));
      focusDist = distance;
    } else if (mode === "helicopter") {
      const orbit = helicopterOrbit(L, W, wallTime, bm, bym);
      camera.position.set(orbit.x, orbit.y, orbit.z);
      _aim.set(orbit.aimX, orbit.aimY, orbit.aimZ);
      camera.lookAt(_aim);
      const distance = camera.position.distanceTo(_aim);
      vertical = 2 * Math.atan(Math.max((L + 16) / aspect, W + 22) / (distance * 2.25));
      focusDist = distance;
    } else if (mode === "blimp") {
      const cx = L * 0.5 + (x - L * 0.5) * 0.36;
      const cz = W * 0.5 + 28 + (z - W * 0.5) * 0.24;
      camera.position.set(cx, 58, cz);
      _aim.set(L * 0.5 + (x - L * 0.5) * 0.54, 0.8, W * 0.5 + (z - W * 0.5) * 0.44);
      camera.lookAt(_aim);
      const distance = camera.position.distanceTo(_aim);
      vertical = 2 * Math.atan(Math.max((L + 14) / aspect, W + 18) / (distance * 2.25));
      focusDist = distance;
    } else if (mode === "spidercam") {
      const attackDir = bm > L * 0.55 ? 1 : bm < L * 0.45 ? -1 : ballDirX >= 0 ? 1 : -1;
      spiderSide = reset ? attackDir : spiderSide + (attackDir - spiderSide) * (1 - Math.exp(-stepDt * 1.1));
      const sx = clamp(x - spiderSide * 19.5, 4, L - 4);
      const sz = clamp(z + (W * 0.5 - z) * 0.32 + 12.5, 5, W - 3);
      const sy = clamp(12.8 + Math.min(bm, L - bm) * 0.08 + bz * 0.28, 12.2, 17.5);
      _desiredPos.set(sx, sy, sz);
      if (reset || smoothPos.distanceTo(_desiredPos) > 28) smoothPos.copy(_desiredPos);
      else smoothPos.lerp(_desiredPos, 1 - Math.exp(-stepDt * 3.4));
      camera.position.copy(smoothPos);
      _aim.set(clamp(x + ahead.x * 0.7, 0, L), Math.max(0.75, y), clamp(z + ahead.z * 0.7, 0, W));
      camera.lookAt(_aim);
      const distance = camera.position.distanceTo(_aim);
      const span = clamp(24 + ahead.speed * 0.42, 23, 38);
      vertical = 2 * Math.atan(span / (2 * distance * clamp(aspect, 1.16, 2.12)));
      focusDist = distance;
    } else if (mode === "cornerJib") {
      const cx = end === 0 ? -2.9 : L + 2.9;
      const cz = cornerZ === 0 ? -2.9 : W + 2.9;
      const sweep = Math.sin(wallTime * 0.55) * 1.4;
      camera.position.set(cx + (end === 0 ? -0.4 : 0.4), 3.6 + Math.cos(wallTime * 0.4) * 0.5, cz + sweep * 0.35);
      const boxAimX = end === 0 ? clamp(x, 4, 24) : clamp(x, L - 24, L - 4);
      _aim.set(boxAimX, Math.max(1.0, y), clamp(z, W * 0.22, W * 0.78));
      camera.lookAt(_aim);
      const distance = camera.position.distanceTo(_aim);
      const span = clamp(14 + distance * 0.36, 16, 36);
      vertical = 2 * Math.atan(span / (2 * distance * clamp(aspect, 1.16, 2.12)));
      focusDist = distance;
    } else if (mode === "goalNet") {
      const gx = end === 0 ? -1.45 : L + 1.45;
      const gz = W * 0.5 + clamp((z - W * 0.5) * 0.14, -2.2, 2.2);
      camera.position.set(gx, 1.38, gz);
      const lookX = end === 0 ? Math.max(6, x) : Math.min(L - 6, x);
      _aim.set(lookX, Math.max(0.85, y), z);
      camera.lookAt(_aim);
      explicitFov = 66;
      focusDist = camera.position.distanceTo(_aim);
    } else if (mode === "behindKeeper") {
      const userSide = opts.side === 1 ? 1 : 0;
      const gkSlot = userSide === 1 ? 11 : 0;
      const gk = f.coords[gkSlot];
      const ownGoalX = (userSide === 0) !== f.flip ? 0 : L;
      const dirToPitch = ownGoalX === 0 ? 1 : -1;
      const gkX = gk ? gk.xm : ownGoalX + dirToPitch * 3.5;
      const gkZ = gk ? gk.ym : W * 0.5;
      _desiredPos.set(gkX - dirToPitch * 5.8, 4.8, clamp(gkZ + (z - gkZ) * 0.12, W * 0.2, W * 0.8));
      if (reset || smoothPos.distanceTo(_desiredPos) > 25) smoothPos.copy(_desiredPos);
      else smoothPos.lerp(_desiredPos, 1 - Math.exp(-stepDt * 4.5));
      camera.position.copy(smoothPos);
      _aim.set(x * 0.72 + (L * 0.5) * 0.28, Math.max(0.9, y), z * 0.78 + (W * 0.5) * 0.22);
      camera.lookAt(_aim);
      const distance = camera.position.distanceTo(_aim);
      const span = clamp(24 + distance * 0.42, 28, 56);
      vertical = 2 * Math.atan(span / (2 * distance * clamp(aspect, 1.16, 2.12)));
      focusDist = distance;
    } else if (mode === "coOp") {
      // Stay cleanly in front of the near-stand roof lip (W + 10) across every stadium capacity
      camera.position.set(x * 0.46 + L * 0.27, 26, Math.min(W + 9.5, z * 0.25 + W + 8.5));
      camera.lookAt(x * 0.76 + L * 0.12, 0.7, z * 0.65 + W * 0.175);
      const distance = camera.position.distanceTo(target);
      vertical = 2 * Math.atan(60 / (2 * distance * clamp(aspect, 1.16, 2.12)));
      focusDist = distance;
    } else if (mode === "reverseBroadcast") {
      camera.position.set(x * 0.63 + L * 0.185, 15.2, Math.max(-7, z - 39));
      camera.lookAt(x, y, z);
      const distance = camera.position.distanceTo(target);
      vertical = 2 * Math.atan(spanNow / (2 * distance * clamp(aspect, 1.16, 2.12)));
      vertical = Math.max(vertical, 2 * Math.atan((bz * 0.52 + 1.98) / distance));
      focusDist = distance;
    } else if (mode === "aerial") {
      camera.position.set(L / 2, 105, W / 2 + 37);
      camera.lookAt(L / 2, 0, W / 2 + 3);
      const near = Math.hypot(105, 37) - W * 0.2;
      vertical = 2 * Math.atan(Math.max((L + 17) / aspect, W + 14) / (near * 2));
      focusDist = camera.position.distanceTo(target);
    } else {
      if (mode === "follow") {
        camera.position.set(x - direction * 5.4, 3.6, z + 4.4);
      } else if (mode === "goalLine") {
        camera.position.set(end + (end === 0 ? -1 : 1) * 1.15, 3.42, W + 4);
      } else if (mode === "end") {
        camera.position.set(-5.1, 10 + x * 0.11, W / 2 + (z - W / 2) * 0.3);
      } else if (close) {
        // Move along the field side of the boards when play comes near.
        const shift = clamp(z - W + 17, 0, 17);
        camera.position.set(x - Math.tanh((x - L / 2) / 18) * (4 + shift * 0.7), 2.63 + shift * 0.24, Math.min(W + 3.1, z + 20));
      } else {
        camera.position.set(x * 0.63 + L * 0.185, 15, Math.min(W + 7, z + 39));
      }
      camera.lookAt(x, y, z);
      const distance = camera.position.distanceTo(target);
      const span =
        mode === "follow"
          ? 8.6
          : mode === "goalLine"
            ? clamp(12 + distance * 0.31, 15, 36)
            : mode === "end"
              ? clamp(17 + distance * 0.67, 23, 62)
              : close
                ? 14.6
                : spanNow;
      vertical = 2 * Math.atan(span / (2 * distance * clamp(aspect, 1.16, 2.12)));
      // Include high clearances as well as the patch of turf below them.
      vertical = Math.max(vertical, 2 * Math.atan((bz * 0.52 + 1.98) / distance));
      focusDist = distance;
    }

    previous = mode;
    camera.fov = explicitFov != null ? clamp(explicitFov, 14, 100) : clamp(T.MathUtils.radToDeg(vertical), 14, 100);
    camera.updateProjectionMatrix();
    camera.updateMatrixWorld();
    return { distance: focusDist, hidden, povSlot, managerPos };
  };
}

function precipitation(scene: T.Scene, L: number, W: number, weather: string, detail: number) {
  if (weather !== "snow" && weather !== "rain") return () => {};
  const snow = weather === "snow";
  const geo = new T.BufferGeometry(),
    rng = randomStream(273);
  const points = new Float32Array(Math.round((snow ? 2900 : 4800) * [0.24, 0.53, 1, 1.5][detail]) * 3);
  for (let i = 0; i < points.length; i += 3) {
    points[i] = rng() * (L + 10) - 5;
    points[i + 1] = rng() * 22;
    points[i + 2] = rng() * (W + 10) - 5;
  }
  const position = new T.BufferAttribute(snow ? points.slice() : new Float32Array(points.length * 2), 3);
  geo.setAttribute("position", position);
  scene.add(
    snow
      ? new T.Points(geo, new T.PointsMaterial({ color: 0xeaf6ff, transparent: true, opacity: 0.8, size: 0.095, depthWrite: false }))
      : new T.LineSegments(geo, new T.LineBasicMaterial({ color: 0xdcedff, transparent: true, opacity: 0.19, depthWrite: false })),
  );
  return (time: number) => {
    for (let i = 0; i < points.length; i += 3) {
      const y = T.MathUtils.euclideanModulo(points[i + 1] - time * (snow ? 1.5 : 13), 22);
      const x = points[i] - y * 0.2,
        z = points[i + 2];
      if (snow) position.setXYZ(i / 3, x + 0.25 * Math.sin(time * 2 + z), y, z);
      else {
        position.setXYZ((2 * i) / 3, x, y, z);
        position.setXYZ((2 * i) / 3 + 1, x - 0.035, y + 0.175, z);
      }
    }
    position.needsUpdate = true;
  };
}

function contactShadows(
  scene: T.Scene,
  boots: T.Bone[],
  centres: T.Vector3[],
  sideline: T.SkinnedMesh[],
  light: ReturnType<typeof lights>["state"],
  mapped: boolean,
) {
  // A dark core for the turf right under a boot, and a wide soft falloff
  // for the occlusion a whole body throws on the grass around it.
  const blob = (core: string, mid: string, stop: number) =>
    texture(64, 64, (g) => {
      const grad = g.createRadialGradient(32, 32, 0, 32, 32, 32);
      grad.addColorStop(0, core);
      grad.addColorStop(stop, mid);
      grad.addColorStop(1, "#00140600");
      g.fillStyle = grad;
      g.fillRect(0, 0, 64, 64);
    });
  const layer = (map: T.Texture, opacity: number, count: number) => {
    const mesh = new T.InstancedMesh(
      new T.PlaneGeometry(1, 1).rotateX(-Math.PI / 2),
      new T.MeshBasicMaterial({ map, transparent: true, depthWrite: false, opacity, toneMapped: false }),
      count,
    );
    mesh.frustumCulled = false;
    mesh.renderOrder = 1;
    scene.add(mesh);
    return mesh;
  };
  // Without a shadow map the painted shadows carry all of the grounding.
  const shadows = layer(blob("#000e09d8", "#0012066a", 0.42), mapped ? 0.78 : 1, 26 + sideline.length);
  const contacts = layer(blob("#000a06f2", "#000e0880", 0.36), mapped ? 0.9 : 1, boots.length + sideline.length * 2);
  // Long soft shadows on Low: one away from the sun, and a faint one away from each bank of lamps.
  const long = blob("#00100895", "#0012064a", 0.5);
  const casts = mapped
    ? []
    : [
        { mesh: layer(long, 1, 25), from: [undefined], strength: () => light.sun },
        { mesh: layer(long, 0, 100), from: light.places, strength: () => 0.42 * light.lamps },
      ];
  const m = new T.Matrix4(),
    q = new T.Quaternion(),
    up = new T.Vector3(0, 1, 0),
    foot = new T.Vector3(),
    stretch = new T.Vector3(),
    at = new T.Vector3();
  return (f: MatchFrame, actors: MatchActors, intro: boolean) => {
    shadows.count = contacts.count = 0;
    // Right under a player none of the four banks reaches the grass.
    if (mapped) (shadows.material as T.MeshBasicMaterial).opacity = 0.78 + 0.22 * light.lamps;
    for (const { mesh, strength } of casts) {
      mesh.count = 0;
      mesh.visible = strength() > 0;
      (mesh.material as T.MeshBasicMaterial).opacity = strength();
    }
    const add = (x: number, z: number, r: number) => shadows.setMatrixAt(shadows.count++, m.makeScale(r, 1, r * 0.76).setPosition(x, 0.018, z));
    const d = new T.Vector3();
    const throwShadow = (x: number, z: number) => {
      for (const { mesh, from } of casts)
        if (mesh.visible)
          for (const lamp of from) {
            if (lamp) d.set(lamp[0] - x, lamp[1], lamp[2] - z);
            else d.copy(light.direction);
            // Ground projection of a 1.8 m body, clamped for a low winter sun.
            const flat = Math.max(0.05, Math.hypot(d.x, d.z));
            const reach = Math.min(3.2, 1.8 / Math.max(0.45, d.y / flat));
            q.setFromAxisAngle(up, Math.atan2(-d.x, -d.z));
            at.set(x - (d.x / flat) * reach * 0.5, 0.017, z - (d.z / flat) * reach * 0.5);
            mesh.setMatrixAt(mesh.count++, m.compose(at, q, stretch.set(0.62, 1, reach + 0.5)));
          }
    };
    function plantShadow(boot: T.Bone) {
      boot.localToWorld(foot.set(0, -0.078, 0.06));
      const lift = clamp(foot.y / 0.16, 0, 1);
      if (lift >= 1) return;
      boot.localToWorld(at.set(0, -0.078, 0.2));
      const r = 0.36 * (1 - 0.55 * lift);
      q.setFromAxisAngle(up, Math.atan2(at.x - foot.x, at.z - foot.z));
      contacts.setMatrixAt(contacts.count++, m.compose(foot.setY(0.019), q, stretch.set(r * 0.72, 1, r * 1.3)));
    }
    for (const person of sideline) {
      if (!person.visible) continue;
      const c = person.boundingSphere!.center;
      add(c.x, c.z, 0.93);
      if (person.castShadow) {
        plantShadow(person.skeleton.bones[5]);
        plantShadow(person.skeleton.bones[11]);
      }
    }
    f.coords.forEach((p, i) => {
      if (!p) return;
      add(centres[i].x, centres[i].z, mapped ? 1.05 : 1.2);
      throwShadow(centres[i].x, centres[i].z);
    });
    // Tight, height-weighted occlusion follows each planted boot.
    boots.forEach((boot, j) => {
      if (j < 44 ? !f.coords[j >> 1] : intro) return;
      plantShadow(boot);
    });
    if (!intro) {
      const o = actors.officials;
      add(o.refX, o.refY, 1.15);
      add(o.ar1X, -1.55, 1.15);
      add(o.ar2X, f.W + 1.55, 1.15);
      throwShadow(o.refX, o.refY);
      add(f.bm, f.bym, 0.44 + Math.min(1, f.bz * 0.23));
    }
    shadows.instanceMatrix.needsUpdate = contacts.instanceMatrix.needsUpdate = true;
    for (const { mesh } of casts) mesh.instanceMatrix.needsUpdate = true;
  };
}

export async function createStadium(
  match: LiveStart | PlayedMatch,
  pitch: Pitch,
  onError: (error: unknown) => void,
  quality: Quality,
  signal: AbortSignal,
) {
  const budget = presets[quality];
  const { pitch_length: L, pitch_width: W } = pitch;
  const { home, away } = match;
  const { visuals } = match;
  const attendance = "fixture" in match ? match.fixture?.result : match;
  const weather = String(match.weather).toLowerCase();
  const day = daylight(match, weather);
  const night = day.floodlit;
  const scene = new T.Scene(),
    camera = new T.PerspectiveCamera(36, 1, 0.15, 420);
  const renderer = new T.WebGLRenderer({ antialias: false, powerPreference: quality === "low" ? "low-power" : "high-performance" });
  // Scene shading stays linear. Only the final pass writes display sRGB.
  renderer.outputColorSpace = T.SRGBColorSpace;
  const canvas = renderer.domElement;
  canvas.dataset.quality = quality;
  const governor = new ResolutionGovernor();
  const clock = new PlayClock();
  const maxSize = Math.min(
    renderer.capabilities.maxTextureSize,
    renderer.getContext().getParameter(renderer.getContext().MAX_RENDERBUFFER_SIZE),
  );

  renderer.shadowMap.enabled = !!budget.shadow;
  renderer.shadowMap.type = T.PCFSoftShadowMap;
  canvas.addEventListener("webglcontextlost", onError);
  const lens = broadcastLens(renderer, camera, budget, { night, weather, glow: night || budget.detail >= 2, film: true });
  const grades = [gradeFor(true, weather), gradeFor(false, weather)];
  // A white shirt in the sun spreads a little light in the lens, too.
  if (!night) lens.grade(grades[1], 0.03);
  const resources = new Set<{ dispose(): void }>();
  let shared: Map<number, T.BufferGeometry> | undefined;
  let athlete: AthleteArt | undefined;
  let disposed = false;
  function dispose() {
    if (disposed) return;
    disposed = true;
    canvas.removeEventListener("webglcontextlost", onError);
    if (scene.environment) resources.add(scene.environment);
    shared?.forEach((geometry) => resources.add(geometry));
    athlete?.geometries.forEach((geometry) => resources.add(geometry));
    if (athlete) [athlete.features, athlete.kit, athlete.shadow, athlete.faces, ...athlete.skins].forEach((map) => resources.add(map));
    scene.traverse((object) => {
      if (object instanceof T.SkinnedMesh) resources.add(object.skeleton);
      if (object instanceof T.InstancedMesh) resources.add(object);
      if (object instanceof T.Light) resources.add(object);
      if (object instanceof T.Mesh || object instanceof T.Points || object instanceof T.Line) {
        resources.add(object.geometry);
        const materials = Array.isArray(object.material) ? object.material : [object.material];
        for (const material of materials) {
          resources.add(material);
          for (const key of ["map", "emissiveMap", "normalMap", "roughnessMap", "metalnessMap", "aoMap"] as const) {
            if (material[key]) resources.add(material[key]);
          }
          if (material.userData.prints) resources.add(material.userData.prints);
        }
      }
    });
    resources.forEach((r) => r.dispose());
    lens.dispose();
    renderer.dispose();
    if (!renderer.getContext().isContextLost()) renderer.forceContextLoss();
    canvas.remove();
  }
  try {
    // The MakeHuman athlete and optional 3D stadium bundle; on any failure the
    // procedural body / procedural stands take over seamlessly.
    const [art, modelled, stadiumAsset, brands] = await Promise.all([
      loadStadiumArt(renderer, signal),
      loadAthlete(signal).catch((error) => {
        signal.throwIfAborted();
        console.warn("Using the code-built athlete", error);
        return undefined;
      }),
      loadStadiumModel(match, L, W, quality, signal).catch((error) => {
        signal.throwIfAborted();
        console.warn("Using procedural stadium stands", error);
        return undefined;
      }),
      loadBrands(match, signal).catch((error) => {
        console.warn("Using plain shirts and boards", error);
        return undefined;
      }),
    ]);
    athlete = modelled;
    resources.add(art.turf);
    resources.add(art.crowd);
    if (art.fans) resources.add(art.fans);
    signal.throwIfAborted();
    canvas.dataset.texture = art.turf instanceof T.CompressedTexture ? "ktx2" : "webp";
    canvas.dataset.stadium = stadiumAsset ? stadiumAsset.slug : "procedural";
    const people = new Map([...home.starters, ...away.starters, ...home.bench, ...away.bench].map((p) => [p.id, p]));
    const colours = [home.kit_primary, resolveAwayKit(home.kit_primary, away.kit_primary, away.kit_secondary).primary];
    const weatherFx = precipitation(scene, L, W, weather, budget.detail);
    const floodlightsWorld = stadiumAsset?.meta.lighting?.floodlights?.map(
      ([fx, fy, fz]): [number, number, number] => [fx + L * 0.5, fy, fz + W * 0.5],
    );
    const lampTops = masts(visuals?.bowl?.design, visuals?.capacity ?? attendance?.attendance ?? 32000, L, W);
    const sun = lights(scene, L, W, day, weather, budget, renderer, floodlightsWorld, stadiumAsset ? undefined : lampTops);
    const finish = stadiumAsset ? undefined : standFinish(quality, { night, wet: weather === "rain" });
    if (finish) resources.add(finish);
    const startOfStands = scene.children.length;
    const crowd = stadiumAsset
      ? mountStadiumModel(scene, stadiumAsset, { ...match, ...attendance }, L, W, night, art.crowd, budget, art.fans, brands)
      : buildStands(scene, { ...match, ...attendance }, L, W, night, art.crowd, budget, art.fans, finish, brands);
    sun.stands(scene.children.slice(startOfStands));
    const fronts = shirtFronts(brands, budget.detail);
    resources.add(fronts);
    const players = buildPlayers(scene, home, away, art.faces, visuals?.looks, budget, weather === "rain", athlete, fronts, visuals, match.conditions);
    shared = players.geometries;
    const staff = touchline(
      scene,
      L,
      W,
      [home, away],
      colours,
      art.faces,
      visuals?.looks,
      players.geometry,
      budget,
      weather === "rain",
      athlete,
      players.outfits,
      visuals?.bench_staff,
      fronts,
    );
    const pitchFx = buildPitch(
      scene,
      L,
      W,
      weather,
      match.conditions?.pitch ?? 75,
      night,
      art.turf,
      budget,
      Math.min(maxSize, budget.turf),
      visuals?.surface,
    );
    const comeOut = beforeKickOff(players, athlete?.motion, L, W, [home.club_id, away.club_id], crowd.exit);
    const heat = heatLayer(scene, L, W);
    const follow = cameraOperator(camera);
    const foreground = new T.Vector3(),
      aim = new T.Vector3(),
      shown = { x: 0, z: 0, half: 0 };
    const dynamicDirector = createDynamicDirectorState();
    const shadow = contactShadows(scene, players.boots, players.centres, staff.models, sun.state, !!budget.shadow);
    const ball = new T.Group();
    // One ball design per competition; mud in the rain or on a poor pitch.
    const competition = "fixture" in match ? match.fixture.competition_id : match.competition_id;
    const ground = match.conditions?.pitch ?? 75;
    const leather = ballMesh(weather === "snow", competition, weather === "rain", weather === "rain" ? 0.35 : ground < 45 ? 0.2 : 0.04);
    ball.add(leather);
    scene.add(ball);
    // The ball that went out, while another one is brought on.
    const other = leather.clone();
    scene.add(other);
    let last = -1,
      flip = false;
    const spin = new T.Vector3(),
      targetBall = new T.Vector3();
    let lastRatio = 0;
    let lastAngle: Angle | undefined;
    /** How far away a free camera is sharp. */
    let sharp = 20;
    let wasIntro = false;
  let lastBottleKickToken = 0;
    const intervals: number[] = [];
    const listener = audioPosition(L, W);
    let lastDraw = 0;
    let lastWallMs = performance.now();
    const startWallMs = lastWallMs;
    const metrics = {
      fps: 0,
      p95: 0,
      nearFans: 0,
      draws: 0,
      triangles: 0,
      textureCount: 0,
      resolution: 1,
      overloaded: false,
      angle: "broadcast" as Angle,
      povPlayer: "",
      interactTarget: null as FocusedInteractable | null,
      managerZone: null as ManagerZoneStatus | null,
      ballDistance: 0,
    };
    renderer.info.autoReset = false;
    function draw(
      mode: CameraMode,
      ctx: CanvasRenderingContext2D,
      f: MatchFrame,
      actors: MatchActors,
      events: MatchEvent[],
      opts: ViewOptions,
      cameraControl?: CameraControlInput,
    ) {
      const { width, height } = opts;
      if (disposed || width < 1 || height < 1) return [];
      try {
        const now = performance.now();
        const realDt = clamp((now - lastWallMs) / 1000, 0.001, 0.1);
        lastWallMs = now;
        const wallTime = (now - startWallMs) / 1000;
        const time = f.viewFrame / f.fps;
        const [minute, extra] = minuteParts(f.periods, f.fps, f.viewFrame);
        const pulse = matchPulse(events, f.viewFrame, f.fps, minute + extra);
        const ballSpeed = mode === "director" ? lead(f).speed : 0;
        const angle = selectAngle(mode, f, pulse, opts, attendance?.attendance !== 0, actors, dynamicDirector, ballSpeed);
        const intro = angle === "stadium_pan" || angle === "procession" || angle === "photo" || angle === "huddle";
        const cut = lastAngle !== angle;
        lastAngle = angle;
        const dt = (wasIntro && !intro) || last < 0 || time < last || time - last > 0.7 || flip !== f.flip ? -1 : time - last;
        last = time;
        flip = f.flip;
        const state = clock.read(now, dt);
        if (state !== "again") governor.observe(now, state === "playing");
        const gap = now - lastDraw;
        if (state === "paused" || gap >= 1000) {
          lastDraw = 0;
          intervals.length = 0;
        } else if (state === "playing") {
          if (lastDraw && gap > 0) intervals.push(gap);
          lastDraw = now;
          if (intervals.length >= 45) {
            metrics.fps = Math.round((1000 * intervals.length) / intervals.reduce((sum, n) => sum + n, 0));
            metrics.p95 = Math.round(intervals.sort((a, b) => a - b)[Math.ceil(intervals.length * 0.95) - 1]);
            intervals.length = 0;
          }
        }
        const hudRatio = pixelRatio(budget, width, height, window.devicePixelRatio, maxSize);
        const ratio = hudRatio * governor.scale;
        const hud = ctx.canvas;
        if (hud.width !== Math.round(width * hudRatio) || hud.height !== Math.round(height * hudRatio)) {
          hud.width = Math.round(width * hudRatio);
          hud.height = Math.round(height * hudRatio);
        }
        // The 2D pitch is letterboxed. Its inline CSS dimensions must follow
        // the full viewport in 3D so overlays and hit tests line up with play.
        if (hud.style.width !== width + "px" || hud.style.height !== height + "px") {
          hud.style.width = width + "px";
          hud.style.height = height + "px";
        }
        if (lastRatio !== ratio || canvas.style.width !== width + "px" || canvas.style.height !== height + "px") {
          renderer.setDrawingBufferSize(width, height, ratio);
          canvas.style.width = width + "px";
          canvas.style.height = height + "px";
          lastRatio = ratio;
        }
        ctx.setTransform(hudRatio, 0, 0, hudRatio, 0, 0);
        players.step(f, actors, events, dt);
        // Cameras, contact shadow and mesh must see the same held ball.
        // Keep the shared frame intact for the 2D view and replay logic.
        const held = players.handBall;
        if (held && !intro) f = { ...f, bm: held.x, bym: held.z, bz: held.y - 0.119 };
        if (angle === "stadium_pan") {
          players.models.forEach((m) => {
            m.visible = false;
          });
        } else if (angle === "huddle") {
          huddlePose(players.models, players.profiles, L, W, Math.max(0, (opts.intro ?? WALKOUT_LINEUP_END) - WALKOUT_LINEUP_END));
        } else if (angle === "procession" || angle === "photo") {
          comeOut(angle, opts.intro!, f.slots, captains(f, [home.captain_id, away.captain_id], people));
        }
        // The match clock stands still before kick-off, but the crowd and the staff do not.
        const before = intro ? (opts.intro ?? 0) : undefined;
        wasIntro = intro;
        const special = specialShot(camera, angle, f, opts, pulse, players.models, stadiumAsset?.meta.cameras, players.celebration(), crowd.exit.arch);
        const op =
          special == null
            ? follow(angle, f, actors, players.models, width / height, cut ? -1 : dt, realDt, wallTime, mode === "director", opts, cameraControl)
            : null;
        if (cameraControl) {
          cameraControl.lookDeltaX = 0;
          cameraControl.lookDeltaY = 0;
          cameraControl.zoomDelta = 0;
        }
        const focusDistance = special ?? op!.distance;
        ball.visible = !intro;
        players.detail(camera, canvas.height);
        const { omega, age: spinAge, squash, axis } = ballResponse(f.moves, f.viewFrame, f.fps);
        if (omega && f.bz > 0.015) {
          const sign = f.flip ? 1 : -1;
          spin.set(sign * omega[0], -omega[2], sign * omega[1]);
          const spinAngle = (spin.length() * (1 - Math.exp(-0.22 * spinAge))) / 0.22;
          if (spinAngle > 0) leather.quaternion.setFromAxisAngle(spin.normalize(), spinAngle);
          else leather.quaternion.identity();
        } else if (dt < 0) leather.quaternion.identity();
        else if (!held) {
          spin.set(f.bym - ball.position.z, 0, ball.position.x - f.bm);
          const rollAngle = spin.length() / 0.119;
          if (rollAngle > 0) leather.rotateOnWorldAxis(spin.normalize(), rollAngle);
        }
        // Keep the ball legible in compact windows and high aerial/helicopter views.
        const metresPerPixel =
          (2 * camera.position.distanceTo(targetBall.set(f.bm, f.bz, f.bym)) * Math.tan(T.MathUtils.degToRad(camera.fov / 2))) / height;
        const maxBallRadius = angle === "helicopter" || angle === "blimp" ? 0.44 : 0.36;
        const radius = clamp(2.6 * metresPerPixel, 0.119, maxBallRadius);
        ball.scale.setScalar(radius / 0.119 / Math.sqrt(1 - squash));
        ball.scale[axis] *= (1 - squash) ** 1.5;
        ball.position.set(f.bm, radius + f.bz, f.bym);
        other.visible = !!f.loose && !intro;
        if (f.loose) {
          const { x, y, z } = f.loose;
          const seen = clamp((2.6 * 2 * camera.position.distanceTo(targetBall.set(x, y, z)) * Math.tan(T.MathUtils.degToRad(camera.fov / 2))) / height, 0.119, maxBallRadius);
          spin.set(z - other.position.z, 0, other.position.x - x);
          const turned = spin.length() / 0.119;
          if (turned > 0 && turned < 9) other.rotateOnWorldAxis(spin.normalize(), turned);
          other.scale.setScalar(seen / 0.119);
          other.position.set(x, seen + y, z);
        }
        const userSideNow = opts.side === 1 ? 1 : 0;
        const managerZoneNow =
          angle === "managerPov" && !special && op?.managerPos
            ? evaluateManagerZone(op.managerPos.x, op.managerPos.z, L, W, userSideNow)
            : null;
        const kickTok = cameraControl?.bottleKickToken ?? 0;
        if (kickTok !== lastBottleKickToken) {
          lastBottleKickToken = kickTok;
          staff.kickBottle(userSideNow);
        }
        staff.step(
          f,
          pulse,
          opts.warming,
          realDt,
          op?.managerPos && managerZoneNow
            ? { x: op.managerPos.x, z: op.managerPos.z, side: userSideNow, zone: managerZoneNow.zone }
            : undefined,
          before,
          actors.recentNotes,
        );
        // Hide self-occluding meshes in first-person POV angles (manager, player, referee)
        for (let ci = 0; ci < staff.coaches.length; ci++) {
          if (staff.coaches[ci]) staff.coaches[ci].visible = op?.hidden.hideCoachSide !== ci;
        }
        if (op?.hidden.hidePlayerSlot != null && players.models[op.hidden.hidePlayerSlot]) {
          players.models[op.hidden.hidePlayerSlot].visible = false;
        }
        metrics.nearFans = crowd(time + (before ?? 0), pulse.reaction, pulse.age, camera, canvas.height, minute + extra, pulse.score.join(" – "), pulse, angle);
        staff.detail(camera, canvas.height);
        // A free camera, or one that follows a celebration, can come down to the grass as well.
        const close = CLOSE_GRASS_ANGLES.has(angle) || camera.position.y < 4;
        // Put the fine shadow map and the patch of individual blades in
        // front of low cameras, even when the ball is on the other wing.
        if (close && camera.position.y < 5) {
          const { x, z } = camera.getWorldDirection(foreground);
          foreground.multiplyScalar(3.5).add(camera.position);
          // The lamps throw shadows on all of the pitch that such a camera has in front of it.
          Object.assign(shown, { x: camera.position.x + x * 20, z: camera.position.z + z * 20, half: 26 });
        } else {
          foreground.set(f.bm, 0, f.bym);
          const wide = Math.tan(T.MathUtils.degToRad(camera.fov / 2)) * Math.max(1, camera.aspect);
          Object.assign(shown, { x: f.bm, z: f.bym, half: foreground.distanceTo(camera.position) * wide });
        }
        // The finest shadows of the sun start at the feet of a low camera and reach as far as they go.
        let { x: crispX, z: crispZ } = foreground;
        if (camera.position.y < 6) {
          camera.getWorldDirection(aim).setY(0).normalize();
          crispX = camera.position.x + aim.x * NEAR_SHADOWS * 0.72;
          crispZ = camera.position.z + aim.z * NEAR_SHADOWS * 0.72;
        }
        sun(day.clock(f.periods, f.fps, f.viewFrame), crispX, crispZ, shown);
        if (night) lens.grade(mixGrades(grades[0], grades[1], sun.state.air), 0.03 + 0.18 * sun.state.lamps ** 2);
        pitchFx(f, close, players.boots, foreground);
        shadow(f, actors, intro);
        heat(special ? null : opts.heat, f.flip);
        weatherFx(time);
        let focused: FocusedInteractable | null = null;
        if (angle === "managerPov" && !special) {
          const interactables = buildMatchInteractables(f, actors, [home, away], userSideNow, people, staff.npcs);
          focused = findFocusedInteractable(camera, interactables);
        }
        if (angle === "freeDrone" && !special) {
          let nearest = 20;
          for (const p of f.coords) {
            if (!p) continue;
            const away = _aim.set(p.xm, 1.1, p.ym).distanceTo(camera.position);
            if (away >= nearest) continue;
            _aim.project(camera);
            if (_aim.z < 1 && Math.abs(_aim.x) < 0.42 && Math.abs(_aim.y) < 0.95) nearest = away;
          }
          // Pull the focus from one player to the next, as a camera operator does.
          sharp = cut || dt <= 0 ? nearest : T.MathUtils.damp(sharp, nearest, 7, dt);
        }
        renderer.info.reset();
        lens.render(scene, angle, focusDistance, cut ? -1 : dt, angle === "freeDrone" && !special ? sharp : focused?.distance);
        metrics.draws = renderer.info.render.calls;
        metrics.triangles = renderer.info.render.triangles;
        metrics.textureCount = renderer.info.memory.textures;
        metrics.resolution = governor.scale;
        metrics.overloaded = governor.overloaded;
        if (state === "playing") clock.drawn(performance.now());
        metrics.angle = angle;
        // Sample the final transform after camera smoothing, POV movement and director cuts.
        listener.angle = angle;
        listener.x = camera.position.x;
        listener.y = camera.position.y;
        listener.z = camera.position.z;
        listener.rightX = camera.matrixWorld.elements[0];
        listener.rightZ = camera.matrixWorld.elements[2];
        const povId = op && op.povSlot >= 0 ? f.slots[op.povSlot] : undefined;
        metrics.povPlayer = povId != null ? (people.get(povId)?.name ?? "") : "";
        metrics.interactTarget = focused;
        metrics.managerZone = managerZoneNow;
        metrics.ballDistance = op?.managerPos ? Math.hypot(f.bm - op.managerPos.x, f.bym - op.managerPos.z) : 0;
        canvas.dataset.camera = mode;
        canvas.dataset.angle = angle;
        if (op?.managerPos) {
          canvas.dataset.manager = `${op.managerPos.x.toFixed(1)},${op.managerPos.z.toFixed(1)},${op.managerPos.yaw.toFixed(2)}`;
        } else {
          delete canvas.dataset.manager;
        }
        if (managerZoneNow) {
          canvas.dataset.zone = managerZoneNow.zone;
        } else {
          delete canvas.dataset.zone;
        }
        if (focused) {
          canvas.dataset.interact = focused.target.id;
        } else {
          delete canvas.dataset.interact;
        }
        if (special) ctx.clearRect(0, 0, width, height);
        const hits = special ? [] : drawOverlays(ctx, camera, f, actors, opts, people, colours, op?.hidden.hidePlayerSlot);
        if (focused && !cameraControl?.suppressReticle) {
          const tx = focused.screenX * width;
          const ty = focused.screenY * height;
          const r = clamp(26 - focused.distance * 0.25, 13, 24);
          const arm = 7;
          ctx.save();
          ctx.strokeStyle = "#bcff47";
          ctx.lineWidth = 2;
          ctx.shadowColor = "rgba(0,0,0,0.65)";
          ctx.shadowBlur = 4;
          ctx.beginPath();
          // Four crisp corner brackets framing the targeted NPC
          ctx.moveTo(tx - r, ty - r + arm);
          ctx.lineTo(tx - r, ty - r);
          ctx.lineTo(tx - r + arm, ty - r);
          ctx.moveTo(tx + r - arm, ty - r);
          ctx.lineTo(tx + r, ty - r);
          ctx.lineTo(tx + r, ty - r + arm);
          ctx.moveTo(tx - r, ty + r - arm);
          ctx.lineTo(tx - r, ty + r);
          ctx.lineTo(tx - r + arm, ty + r);
          ctx.moveTo(tx + r - arm, ty + r);
          ctx.lineTo(tx + r, ty + r);
          ctx.lineTo(tx + r, ty + r - arm);
          ctx.stroke();
          ctx.restore();
        }
        if (mode === "director") drawBroadcast(ctx, f, pulse, opts, [home, away], people, colours, match.stadium, angle);
        return hits;
      } catch (error) {
        onError(error);
        return [];
      }
    }
    return { canvas, draw, dispose, metrics, listener };
  } catch (error) {
    dispose();
    throw error;
  }
}
