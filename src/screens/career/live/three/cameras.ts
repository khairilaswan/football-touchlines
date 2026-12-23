import * as T from "three";
import type { MatchActors, MatchFrame } from "../matchFrame";
import type { Pulse } from "./atmosphere";
import { coachPosition } from "./touchline";
import {
  createManagerGestureState,
  stepManagerGesture,
  triggerManagerGesture,
  type ManagerGestureState,
} from "./touchlinePresence";

const clamp = T.MathUtils.clamp;

export type CameraMode =
  | "director"
  | "broadcast"
  | "reverseBroadcast"
  | "coOp"
  | "aerial"
  | "touchline"
  | "goalLine"
  | "end"
  | "behindKeeper"
  | "managerPov"
  | "dugoutSeat"
  | "playerPov"
  | "follow"
  | "ballCam"
  | "refCam"
  | "fanPov"
  | "spidercam"
  | "helicopter"
  | "blimp"
  | "cornerJib"
  | "goalNet"
  | "freeDrone";

export type Angle =
  | Exclude<CameraMode, "director">
  | "dugout"
  | "crowd"
  | "portrait"
  | "procession"
  | "photo"
  | "stadium_pan"
  | "huddle";

export type CameraGroupId = "broadcast" | "tactical" | "pov" | "cinematic";

export interface CameraDescriptor {
  id: CameraMode;
  label: string;
  group: CameraGroupId;
  interactive?: "manager" | "drone" | "player";
  hint?: string;
}

export const CAMERA_GROUPS: { id: CameraGroupId; label: string }[] = [
  { id: "broadcast", label: "Broadcast" },
  { id: "tactical", label: "Tactical" },
  { id: "pov", label: "POV & Tracking" },
  { id: "cinematic", label: "Aerial & Cinematic" },
];

export const CAMERA_MODES: CameraDescriptor[] = [
  { id: "director", label: "3D · Dynamic TV", group: "broadcast" },
  { id: "broadcast", label: "3D · Broadcast", group: "broadcast" },
  { id: "reverseBroadcast", label: "3D · Reverse broadcast", group: "broadcast" },
  { id: "touchline", label: "3D · Touchline", group: "broadcast" },
  { id: "goalLine", label: "3D · Goal line", group: "broadcast" },
  { id: "end", label: "3D · Behind goal", group: "broadcast" },
  { id: "coOp", label: "3D · Co-Op analyst", group: "tactical" },
  { id: "aerial", label: "3D · Aerial", group: "tactical" },
  { id: "behindKeeper", label: "3D · Behind keeper", group: "tactical" },
  {
    id: "managerPov",
    label: "3D · Manager POV",
    group: "pov",
    interactive: "manager",
    hint: "WASD move · Drag/Lock look · E interact · B zoom · 1-4 shouts · R reset",
  },
  { id: "dugoutSeat", label: "3D · Dugout seat", group: "pov" },
  {
    id: "playerPov",
    label: "3D · Player POV",
    group: "pov",
    interactive: "player",
    hint: "Drag to glance · [ / ] switch player · R auto-carrier",
  },
  { id: "follow", label: "3D · Player cam", group: "pov" },
  { id: "ballCam", label: "3D · Ball cam", group: "pov" },
  { id: "refCam", label: "3D · Ref cam", group: "pov" },
  { id: "fanPov", label: "3D · Fan in stands", group: "pov" },
  { id: "spidercam", label: "3D · Spidercam", group: "cinematic" },
  { id: "helicopter", label: "3D · Helicopter", group: "cinematic" },
  { id: "blimp", label: "3D · Blimp / Skycam", group: "cinematic" },
  { id: "cornerJib", label: "3D · Corner jib", group: "cinematic" },
  { id: "goalNet", label: "3D · Goal-net cam", group: "cinematic" },
  {
    id: "freeDrone",
    label: "3D · Free drone",
    group: "cinematic",
    interactive: "drone",
    hint: "WASD fly · Q/E height · Shift boost · Drag/Lock look · R reset",
  },
];

export const CAMERA_MODE_MAP: Record<CameraMode, CameraDescriptor> = Object.fromEntries(
  CAMERA_MODES.map((entry) => [entry.id, entry]),
) as Record<CameraMode, CameraDescriptor>;

export const CLOSE_GRASS_ANGLES = new Set<Angle>([
  "touchline",
  "follow",
  "portrait",
  "managerPov",
  "dugoutSeat",
  "playerPov",
  "ballCam",
  "refCam",
  "goalNet",
  "cornerJib",
]);

export function farPlaneFor(angle: Angle): number {
  if (angle === "helicopter" || angle === "blimp" || angle === "freeDrone") return 760;
  if (angle === "stadium_pan") return 560;
  return 420;
}

export interface CameraControlInput {
  forward: number;
  right: number;
  up: number;
  sprint: boolean;
  lookDeltaX: number;
  lookDeltaY: number;
  zoomDelta: number;
  resetToken: number;
  autoTrackBall: boolean;
  playerSlotOffset: number | null;
  isLooking: boolean;
  suppressReticle?: boolean;
  bottleKickToken?: number;
  binoculars?: boolean;
  gestureToken?: number;
  gestureKind?: "encourage" | "demand_more" | "calm_down" | "focus";
}

export function createCameraControlInput(): CameraControlInput {
  return {
    forward: 0,
    right: 0,
    up: 0,
    sprint: false,
    lookDeltaX: 0,
    lookDeltaY: 0,
    zoomDelta: 0,
    resetToken: 0,
    autoTrackBall: false,
    playerSlotOffset: null,
    isLooking: false,
    bottleKickToken: 0,
    binoculars: false,
    gestureToken: 0,
  };
}

export interface ManagerRigState {
  initialized: boolean;
  side: number;
  x: number;
  y: number;
  z: number;
  yaw: number;
  pitch: number;
  fov: number;
  baseFov: number;
  bobPhase: number;
  lastResetToken: number;
  lastGestureToken: number;
  manualLookActive: boolean;
  gesture: ManagerGestureState;
}

export function createManagerRigState(): ManagerRigState {
  return {
    initialized: false,
    side: 0,
    x: 43,
    y: 1.72,
    z: 70.47,
    yaw: Math.PI,
    pitch: -0.04,
    fov: 54,
    baseFov: 54,
    bobPhase: 0,
    lastResetToken: 0,
    lastGestureToken: 0,
    manualLookActive: false,
    gesture: createManagerGestureState(),
  };
}

/**
 * Steps the first-person Manager POV rig using WASD + mouse look + zoom.
 * Coordinates: X along pitch length [0..L], Z across pitch width [0..W].
 * Dugouts sit on the z > W sideline (near side). Facing into the pitch is yaw ≈ 0 toward -Z
 * under our right-handed convention: forward = (sin(yaw), 0, -cos(yaw)).
 */
export function stepManagerRig(
  state: ManagerRigState,
  input: CameraControlInput,
  L: number,
  W: number,
  side: number,
  ballX: number,
  ballY: number,
  ballZ: number,
  dt: number,
) {
  const safeSide = side === 1 ? 1 : 0;
  const resetRequested = !state.initialized || state.side !== safeSide || input.resetToken !== state.lastResetToken;
  if (resetRequested) {
    const start = coachPosition(L, W, safeSide, 0);
    state.initialized = true;
    state.side = safeSide;
    state.x = start.x;
    state.z = start.z;
    state.y = 1.72;
    const dx = ballX - state.x;
    const dz = ballZ - state.z;
    // Forward direction is (sin(yaw), 0, -cos(yaw))
    state.yaw = Math.atan2(dx, -dz);
    state.pitch = -0.04;
    state.fov = 54;
    state.baseFov = 54;
    state.bobPhase = 0;
    state.lastResetToken = input.resetToken;
    state.manualLookActive = false;
  }

  const stepDt = clamp(dt > 0 ? dt : 0.016, 0.001, 0.12);

  if (input.gestureToken && input.gestureToken !== state.lastGestureToken && input.gestureKind) {
    state.lastGestureToken = input.gestureToken;
    triggerManagerGesture(state.gesture, input.gestureKind);
  }
  stepManagerGesture(state.gesture, stepDt);

  if (Math.abs(input.lookDeltaX) > 1e-6 || Math.abs(input.lookDeltaY) > 1e-6) {
    state.manualLookActive = true;
    const sensitivity = 0.0032 * (state.fov / 54);
    state.yaw += input.lookDeltaX * sensitivity;
    state.pitch = clamp(state.pitch - input.lookDeltaY * sensitivity, -0.78, 0.82);
  }

  if (Math.abs(input.zoomDelta) > 1e-6 && !input.binoculars) {
    state.baseFov = clamp(state.baseFov + input.zoomDelta * 0.035, 22, 74);
  }

  const desiredFov = (input.binoculars ? 20 : state.baseFov) + state.gesture.fovOffset;
  const fovAlpha = 1 - Math.exp(-stepDt * 12);
  state.fov = clamp(state.fov + (desiredFov - state.fov) * fovAlpha, 18, 76);

  // Optional auto-track ball while walking (enabled via F key or before manual mouse look).
  if (input.autoTrackBall || !state.manualLookActive) {
    const dx = ballX - state.x;
    const dz = ballZ - state.z;
    const horiz = Math.max(0.5, Math.hypot(dx, dz));
    const targetYaw = Math.atan2(dx, -dz);
    const targetPitch = clamp(Math.atan2(ballY + 0.7 - state.y, horiz), -0.5, 0.55);
    const diffYaw = Math.atan2(Math.sin(targetYaw - state.yaw), Math.cos(targetYaw - state.yaw));
    const trackRate = 1 - Math.exp(-stepDt * (input.autoTrackBall ? 6.5 : 3.2));
    state.yaw += diffYaw * trackRate;
    state.pitch += (targetPitch - state.pitch) * trackRate;
  }

  // Normalize yaw into [-PI, PI]
  state.yaw = Math.atan2(Math.sin(state.yaw), Math.cos(state.yaw));

  // WASD planar movement along the technical area & touchline apron
  const moveLen = Math.hypot(input.forward, input.right);
  if (moveLen > 0.01) {
    const f = input.forward / moveLen;
    const r = input.right / moveLen;
    const speed = input.sprint ? 6.2 : 3.4;
    const sinY = Math.sin(state.yaw);
    const cosY = Math.cos(state.yaw);
    // Forward = (sinY, -cosY), Right = (cosY, sinY)
    const vx = (sinY * f + cosY * r) * speed;
    const vz = (-cosY * f + sinY * r) * speed;
    state.x = clamp(state.x + vx * stepDt, 2.5, L - 2.5);
    // Stay on the touchline apron clear of dugout shelters (W + 3.64) and perimeter boards (W + 5.45)
    state.z = clamp(state.z + vz * stepDt, W + 0.45, W + 3.55);
    state.bobPhase += stepDt * (input.sprint ? 11.5 : 8.2);
  } else {
    state.bobPhase += stepDt * 1.4;
  }

  const walkBob = moveLen > 0.01 ? Math.sin(state.bobPhase) * 0.042 : Math.sin(state.bobPhase) * 0.008;
  state.y = 1.72 + walkBob;
  return state;
}

export interface DroneRigState {
  initialized: boolean;
  x: number;
  y: number;
  z: number;
  yaw: number;
  pitch: number;
  fov: number;
  lastResetToken: number;
}

export function createDroneRigState(): DroneRigState {
  return {
    initialized: false,
    x: 52.5,
    y: 24,
    z: 92,
    yaw: 0,
    pitch: -0.34,
    fov: 50,
    lastResetToken: 0,
  };
}

export function stepDroneRig(state: DroneRigState, input: CameraControlInput, L: number, W: number, dt: number) {
  if (!state.initialized || input.resetToken !== state.lastResetToken) {
    state.initialized = true;
    state.x = L * 0.5;
    state.y = 24;
    state.z = W + 24;
    state.yaw = 0;
    state.pitch = -0.35;
    state.fov = 50;
    state.lastResetToken = input.resetToken;
  }

  const stepDt = clamp(dt > 0 ? dt : 0.016, 0.001, 0.12);

  if (Math.abs(input.lookDeltaX) > 1e-6 || Math.abs(input.lookDeltaY) > 1e-6) {
    const sensitivity = 0.0034;
    state.yaw = Math.atan2(Math.sin(state.yaw + input.lookDeltaX * sensitivity), Math.cos(state.yaw + input.lookDeltaX * sensitivity));
    state.pitch = clamp(state.pitch - input.lookDeltaY * sensitivity, -1.48, 0.85);
  }

  if (Math.abs(input.zoomDelta) > 1e-6) {
    state.fov = clamp(state.fov + input.zoomDelta * 0.04, 18, 86);
  }

  const speed = input.sprint ? 42 : 17;
  const sinY = Math.sin(state.yaw);
  const cosY = Math.cos(state.yaw);
  const cosP = Math.cos(state.pitch);
  const sinP = Math.sin(state.pitch);

  const forwardX = sinY * cosP;
  const forwardY = sinP;
  const forwardZ = -cosY * cosP;
  const rightX = cosY;
  const rightZ = sinY;

  const moveLen = Math.hypot(input.forward, input.right, input.up);
  if (moveLen > 0.01) {
    const scale = speed * stepDt;
    state.x = clamp(state.x + (forwardX * input.forward + rightX * input.right) * scale, -110, L + 110);
    state.y = clamp(state.y + (forwardY * input.forward + input.up) * scale, 1.1, 160);
    state.z = clamp(state.z + (forwardZ * input.forward + rightZ * input.right) * scale, -110, W + 110);
  }
  return state;
}

export interface PlayerPovState {
  glanceYaw: number;
  glancePitch: number;
  smoothYaw: number;
  initialized: boolean;
  lastSlot: number;
  lastResetToken: number;
}

export function createPlayerPovState(): PlayerPovState {
  return {
    glanceYaw: 0,
    glancePitch: 0,
    smoothYaw: 0,
    initialized: false,
    lastSlot: -1,
    lastResetToken: 0,
  };
}

export interface DynamicDirectorState {
  angle: Angle;
  sinceTime: number;
  lastEventFrame: number;
}

export function createDynamicDirectorState(): DynamicDirectorState {
  return {
    angle: "broadcast",
    sinceTime: -10,
    lastEventFrame: -1,
  };
}

/**
 * Live OB-truck director for Dynamic TV mode. Uses real match telemetry
 * (set pieces, ball speed/zone, recent cards/saves) with hold-time hysteresis
 * so camera cuts feel intentional and never dizzying.
 */
export function selectDynamicLiveAngle(
  state: DynamicDirectorState,
  f: Pick<MatchFrame, "bm" | "bym" | "bz" | "L" | "W" | "viewFrame" | "fps">,
  pulse: Pulse,
  actors: Pick<MatchActors, "setPiece" | "recentCardEv">,
  ballSpeed: number,
  spectators: boolean,
): Angle {
  const time = f.viewFrame / f.fps;
  if (time < state.sinceTime - 0.5) {
    // Rewind / seek detected
    state.angle = "broadcast";
    state.sinceTime = time;
  }
  const held = time - state.sinceTime;
  const nearEnd = Math.min(f.bm, f.L - f.bm);

  // High-priority immediate cuts: set pieces
  if (actors.setPiece === "penalty") {
    return commit(state, "goalNet", time);
  }
  if (actors.setPiece === "corner") {
    return commit(state, "cornerJib", time);
  }
  if (actors.setPiece === "free_kick" && nearEnd < 32) {
    return commit(state, "end", time);
  }

  // Brief reaction cut on yellow/red card while play is stopped
  if (actors.recentCardEv && ballSpeed < 2.2) {
    const cardAge = (f.viewFrame - actors.recentCardEv.frame) / f.fps;
    if (cardAge >= 0.35 && cardAge < 2.4) {
      return commit(state, "dugout", time);
    }
  }

  // Dramatic save cutaway when ball settles right after a save
  if (pulse.event?.kind.type === "save" && pulse.age >= 0.75 && pulse.age < 2.3 && ballSpeed < 4.5) {
    return commit(state, nearEnd < 24 ? "goalNet" : "dugout", time);
  }

  // Release set-piece angles immediately once play clears out of the attacking/defending third
  const staleSetPieceAngle = (state.angle === "cornerJib" || state.angle === "goalNet") && actors.setPiece == null && nearEnd > 28;
  // Keep current open-play cut for at least 3.6 seconds unless returning from a special or cleared set-piece angle
  const minHold = state.angle === "broadcast" ? 4.2 : 3.6;
  if (!staleSetPieceAngle && held < minHold && state.angle !== "dugout" && state.angle !== "crowd" && state.angle !== "portrait") {
    return state.angle;
  }

  // Open-play dynamic director choices:
  // 1) Fast counter-attack / transition through midfield -> Spidercam
  if (ballSpeed > 15.5 && nearEnd > 18 && nearEnd < f.L * 0.48) {
    return commit(state, "spidercam", time);
  }

  // 2) Close sideline build-up on near flank -> Touchline steadicam
  if (f.bym > f.W * 0.78 && ballSpeed < 12 && nearEnd > 14 && nearEnd < 38) {
    return commit(state, "touchline", time);
  }

  // 3) Box scramble / dangerous final third -> Goal line or Spidercam
  if (nearEnd < 18 && f.bym > f.W * 0.22 && f.bym < f.W * 0.78 && ballSpeed < 14) {
    return commit(state, spectators && ((Math.floor(time / 8) % 2) === 0) ? "spidercam" : "goalLine", time);
  }

  // Default anchor: main broadcast gantry
  return commit(state, "broadcast", time);
}

function commit(state: DynamicDirectorState, next: Angle, time: number): Angle {
  if (state.angle !== next) {
    state.angle = next;
    state.sinceTime = time;
  }
  return state.angle;
}

/**
 * Computes helicopter exterior orbit position & target so the camera stays high enough
 * to look cleanly into the bowl past stadium roofs while showcasing floodlights & stands.
 */
export function helicopterOrbit(L: number, W: number, time: number, ballX: number, ballZ: number) {
  const theta = time * 0.145;
  const rx = L * 0.44 + 12;
  const rz = W * 0.56 + 14;
  const cx = L * 0.5 + (ballX - L * 0.5) * 0.22;
  const cz = W * 0.5 + (ballZ - W * 0.5) * 0.22;
  const x = L * 0.5 + Math.cos(theta) * rx;
  const z = W * 0.5 + Math.sin(theta) * rz;
  const y = 76 + Math.sin(theta * 2) * 5;
  return { x, y, z, aimX: cx, aimY: 1.5, aimZ: cz };
}

/**
 * Resolves the active slot index for Player POV (either manual override, focus actor,
 * ball carrier, or nearest player to the ball).
 */
export function resolvePlayerPovSlot(
  f: Pick<MatchFrame, "slots" | "coords" | "bm" | "bym" | "carrierIdx">,
  manualSlot: number | null,
  focusActorId?: number,
): number {
  if (manualSlot != null) {
    const wrapped = ((manualSlot % 22) + 22) % 22;
    if (f.coords[wrapped]) return wrapped;
    for (let step = 1; step < 22; step++) {
      const cand = (wrapped + step) % 22;
      if (f.coords[cand]) return cand;
    }
  }
  if (focusActorId != null) {
    const idx = f.slots.indexOf(focusActorId);
    if (idx >= 0 && f.coords[idx]) return idx;
  }
  if (f.carrierIdx != null && f.coords[f.carrierIdx]) return f.carrierIdx;
  let best = -1;
  let nearest = Infinity;
  for (let i = 0; i < f.coords.length; i++) {
    const p = f.coords[i];
    if (!p) continue;
    const d = (p.xm - f.bm) ** 2 + (p.ym - f.bym) ** 2;
    if (d < nearest) {
      nearest = d;
      best = i;
    }
  }
  return best;
}

export interface HiddenRigTargets {
  hideCoachSide: number | null;
  hidePlayerSlot: number | null;
}

/**
 * Computes look-at target vector from yaw and pitch where forward = (sin(yaw)*cos(pitch), sin(pitch), -cos(yaw)*cos(pitch)).
 */
export function aimFromYawPitch(
  originX: number,
  originY: number,
  originZ: number,
  yaw: number,
  pitch: number,
  out: T.Vector3,
  dist = 20,
) {
  const cosP = Math.cos(pitch);
  return out.set(
    originX + Math.sin(yaw) * cosP * dist,
    originY + Math.sin(pitch) * dist,
    originZ - Math.cos(yaw) * cosP * dist,
  );
}
