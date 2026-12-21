export type ManagerZone = "technical_area" | "touchline_edge" | "straying" | "rival_zone";

export interface RectBounds {
  minX: number;
  maxX: number;
  minZ: number;
  maxZ: number;
}

export interface ManagerZoneStatus {
  zone: ManagerZone;
  label: string;
  warning: string | null;
  distanceOutside: number;
}

export interface TrespassTracker {
  zone: ManagerZone;
  outsideSeconds: number;
  rivalSeconds: number;
  lastWarnAt: number;
  warnCount: number;
}

export interface ManagerGestureState {
  active: boolean;
  kind: "encourage" | "demand_more" | "calm_down" | "focus" | null;
  elapsed: number;
  duration: number;
  pitchOffset: number;
  rollOffset: number;
  fovOffset: number;
}

export interface Point2D {
  x: number;
  z: number;
}

/**
 * Exact painted technical area bounds matching `pitch.ts` (`strokeRect(L/2 - 15, W + 1, 11, 3.4)`
 * for home team 0 and `strokeRect(L/2 + 4, W + 1, 11, 3.4)` for away team 1).
 */
export function technicalAreaBounds(L: number, W: number, team: number): RectBounds {
  const safeTeam = team === 1 ? 1 : 0;
  const minX = safeTeam === 0 ? L * 0.5 - 15 : L * 0.5 + 4;
  return {
    minX,
    maxX: minX + 11,
    minZ: W + 1.0,
    maxZ: W + 4.4,
  };
}

function distOutsideRect(x: number, z: number, rect: RectBounds): number {
  const dx = x < rect.minX ? rect.minX - x : x > rect.maxX ? x - rect.maxX : 0;
  const dz = z < rect.minZ ? rect.minZ - z : z > rect.maxZ ? z - rect.maxZ : 0;
  return Math.hypot(dx, dz);
}

/**
 * Classifies where the manager is currently standing along the touchline relative
 * to their own technical area, the chalk sideline, and the opposing technical area.
 */
export function evaluateManagerZone(
  x: number,
  z: number,
  L: number,
  W: number,
  userSide: number,
): ManagerZoneStatus {
  const side = userSide === 1 ? 1 : 0;
  const own = technicalAreaBounds(L, W, side);
  const rival = technicalAreaBounds(L, W, 1 - side);

  // Small forgiveness margin (0.35m) on own technical box lines so stepping near chalk feels natural
  const insideOwnX = x >= own.minX - 0.35 && x <= own.maxX + 0.35;
  const insideOwnZ = z >= own.minZ - 0.2 && z <= own.maxZ + 0.35;

  if (insideOwnX && insideOwnZ) {
    return {
      zone: "technical_area",
      label: "Technical Area",
      warning: null,
      distanceOutside: 0,
    };
  }

  // Right up against the chalk touchline in front of your own box
  if (insideOwnX && z < own.minZ - 0.2) {
    return {
      zone: "touchline_edge",
      label: "On the Touchline",
      warning: null,
      distanceOutside: own.minZ - z,
    };
  }

  // Trespassing into the opposing manager's technical area
  const insideRivalX = x >= rival.minX - 0.3 && x <= rival.maxX + 0.3;
  if (insideRivalX) {
    return {
      zone: "rival_zone",
      label: "Opposition Box!",
      warning: "Fourth Official: Get back to your own technical area immediately!",
      distanceOutside: distOutsideRect(x, z, own),
    };
  }

  // Strayed outside your painted box (toward halfway or the corner flag)
  return {
    zone: "straying",
    label: "Outside Box",
    warning: "Fourth Official: Step back inside your technical area, boss.",
    distanceOutside: distOutsideRect(x, z, own),
  };
}

export function createTrespassTracker(): TrespassTracker {
  return {
    zone: "technical_area",
    outsideSeconds: 0,
    rivalSeconds: 0,
    lastWarnAt: -999,
    warnCount: 0,
  };
}

export interface TrespassEvent {
  shouldEscalateOfficial: boolean;
  callout: string | null;
}

/**
 * Pure state machine tracking how long the manager lingers outside their technical
 * area or inside the opposing technical area, preventing alert spam via cooldowns.
 */
export function stepTrespassTracker(
  tracker: TrespassTracker,
  zone: ManagerZone,
  dt: number,
  nowSec: number,
): TrespassEvent {
  const stepDt = Math.max(0, Math.min(0.2, dt));
  tracker.zone = zone;

  if (zone === "technical_area" || zone === "touchline_edge") {
    tracker.outsideSeconds = Math.max(0, tracker.outsideSeconds - stepDt * 2.5);
    tracker.rivalSeconds = Math.max(0, tracker.rivalSeconds - stepDt * 3.0);
    return { shouldEscalateOfficial: false, callout: null };
  }

  tracker.outsideSeconds += stepDt;
  if (zone === "rival_zone") {
    tracker.rivalSeconds += stepDt;
  } else {
    tracker.rivalSeconds = Math.max(0, tracker.rivalSeconds - stepDt * 2.0);
  }

  const cooldownOk = nowSec - tracker.lastWarnAt >= 12;
  if (zone === "rival_zone" && tracker.rivalSeconds >= 2.8 && cooldownOk) {
    tracker.lastWarnAt = nowSec;
    tracker.warnCount += 1;
    return {
      shouldEscalateOfficial: true,
      callout: "Fourth Official steps across — you're inside the opposing technical area!",
    };
  }

  if (zone === "straying" && tracker.outsideSeconds >= 5.5 && cooldownOk) {
    tracker.lastWarnAt = nowSec;
    tracker.warnCount += 1;
    return {
      shouldEscalateOfficial: false,
      callout: "Fourth Official waves you back toward your technical area.",
    };
  }

  return { shouldEscalateOfficial: false, callout: null };
}

/**
 * Computes the head look-yaw offset for a touchline NPC (standing facing `npcFacingYaw`,
 * typically Math.PI toward the pitch). When the user manager is nearby in Manager POV,
 * the NPC smoothly turns their head to make eye contact instead of staring strictly at the ball.
 */
export function computeNpcLookYaw(
  npcX: number,
  npcZ: number,
  ballX: number,
  ballZ: number,
  managerPos: Point2D | null | undefined,
  maxAwareDist = 8.5,
  forceTrackManager = false,
): number {
  const defaultLook = Math.atan2(npcX - ballX, npcZ - ballZ);
  if (!managerPos) return defaultLook;

  const dx = managerPos.x - npcX;
  const dz = managerPos.z - npcZ;
  const dist = Math.hypot(dx, dz);
  if (!forceTrackManager && dist > maxAwareDist) return defaultLook;
  if (dist < 0.25) return defaultLook;

  // NPCs face PI (-Z). Head yaw in touchline.ts uses atan2(npcX - targetX, npcZ - targetZ).
  const mgrLook = Math.atan2(npcX - managerPos.x, npcZ - managerPos.z);
  const weight = forceTrackManager ? 0.92 : Math.max(0, Math.min(1, 1 - (dist - 2.0) / Math.max(1, maxAwareDist - 2.0)));
  const diff = Math.atan2(Math.sin(mgrLook - defaultLook), Math.cos(mgrLook - defaultLook));
  return Math.max(-0.92, Math.min(0.92, defaultLook + diff * weight));
}

export function createManagerGestureState(): ManagerGestureState {
  return {
    active: false,
    kind: null,
    elapsed: 0,
    duration: 0.55,
    pitchOffset: 0,
    rollOffset: 0,
    fovOffset: 0,
  };
}

export function triggerManagerGesture(
  state: ManagerGestureState,
  kind: "encourage" | "demand_more" | "calm_down" | "focus",
): ManagerGestureState {
  state.active = true;
  state.kind = kind;
  state.elapsed = 0;
  state.duration = kind === "demand_more" ? 0.62 : 0.52;
  state.pitchOffset = 0;
  state.rollOffset = 0;
  state.fovOffset = 0;
  return state;
}

/**
 * Advances the subtle first-person touchline shout camera impulse (nod / lean / FOV breath)
 * so quick touchline shouts feel tactile and physical without causing motion sickness.
 */
export function stepManagerGesture(state: ManagerGestureState, dt: number): ManagerGestureState {
  if (!state.active || !state.kind) {
    state.pitchOffset = 0;
    state.rollOffset = 0;
    state.fovOffset = 0;
    return state;
  }

  const stepDt = Math.max(0.001, Math.min(0.08, dt));
  state.elapsed += stepDt;
  if (state.elapsed >= state.duration) {
    state.active = false;
    state.kind = null;
    state.elapsed = 0;
    state.pitchOffset = 0;
    state.rollOffset = 0;
    state.fovOffset = 0;
    return state;
  }

  const u = state.elapsed / state.duration;
  const env = Math.sin(Math.PI * u);
  if (state.kind === "demand_more") {
    // Emphatic forward lean + sharp micro-nod
    state.pitchOffset = -0.028 * Math.sin(Math.PI * 2 * u) * (1 - u * 0.4);
    state.rollOffset = 0.014 * Math.sin(Math.PI * 3 * u) * env;
    state.fovOffset = -2.4 * env;
  } else if (state.kind === "encourage") {
    // Upbeat double clap / nod lift
    state.pitchOffset = 0.022 * Math.sin(Math.PI * 2 * u) * env;
    state.rollOffset = 0;
    state.fovOffset = -1.4 * env;
  } else if (state.kind === "calm_down") {
    // Slow steady downward settling breath
    state.pitchOffset = -0.018 * env;
    state.rollOffset = 0;
    state.fovOffset = 1.2 * env;
  } else {
    // Sharp tactical focus lock-in
    state.pitchOffset = 0.01 * env;
    state.rollOffset = 0;
    state.fovOffset = -2.0 * env;
  }
  return state;
}
