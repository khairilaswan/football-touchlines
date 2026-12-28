import type { Position } from "../../../types";

export interface OverlaySettingsSnapshot {
  cameraMode: "full" | "zoom";
  scaleView: "broadcast" | "realistic";
  nameMode: "auto" | "all" | "off";
  hasLiveHeat: boolean;
  blockView: "off" | "lines" | "mine" | "theirs" | "both";
  /** Floating "Line X m · Y m deep · Z m wide" text pills (off by default). */
  blockLabels?: boolean;
  offsideView: "off" | "attacking" | "both";
  tickerPos: string;
  trails: boolean;
  autoReplay: boolean;
  varEnabled: boolean;
}

/**
 * Count how many tactical overlays or non-default broadcast display options are active
 * so the collapsible "Camera & Overlays" button can show a subtle indicator badge.
 */
export function countActiveOverlays(s: OverlaySettingsSnapshot): number {
  let n = 0;
  if (s.cameraMode !== "full") n++;
  if (s.scaleView !== "broadcast") n++;
  if (s.nameMode !== "auto") n++;
  if (s.hasLiveHeat) n++;
  if (s.blockView !== "off") n++;
  if (s.blockView !== "off" && s.blockLabels) n++;
  if (s.offsideView !== "off") n++;
  if (s.tickerPos !== "below") n++;
  if (s.trails) n++;
  return n;
}

export type CanonicalTouchTab = "talk" | "tactics" | "plan" | "analysis";
export type AnyTouchTab = CanonicalTouchTab | "subs" | "in" | "transition" | "out" | "roles" | "shape";

/**
 * Normalize legacy and dock tab names into the canonical touchline tabs.
 * Tactics and Substitutions share the unified V4 "Tactics & Subs" workstation;
 * opening with `"subs"` routes into `"tactics"` and focuses the substitutes bench.
 */
export function normalizeTouchTab(tab: AnyTouchTab, hasTalk = true): CanonicalTouchTab {
  if (tab === "talk") return hasTalk ? "talk" : "tactics";
  if (tab === "plan" || tab === "analysis") return tab;
  return "tactics";
}

export interface BufferGateInput {
  preMatch: boolean;
  engineDone: boolean;
  breakAt: number | null;
  incidentActive: boolean;
  hasError: boolean;
  frameCount: number;
  frame: number;
  fps: number;
  speed: number;
  /** Minimum lookahead buffer in seconds (e.g. Highlight Mode lookahead). */
  lookaheadSec?: number;
  /** When true, stop advancing the engine frontier (e.g. while playing a highlight). */
  pauseAhead?: boolean;
}

/**
 * Pure engine buffer gate for LiveMatchScreen.
 * Critically blocks `api.matchStep` while `preMatch` is active so players never
 * simulate or appear in kick-off formations before the dressing-room team talk & kick-off.
 */
export function shouldBufferMatchFrames(input: BufferGateInput): boolean {
  if (input.preMatch || input.engineDone || input.breakAt !== null || input.incidentActive || input.hasError) {
    return false;
  }
  const buffered = input.frameCount - input.frame;
  const targetSec = input.pauseAhead ? 4 : Math.max(10, input.speed, input.lookaheadSec ?? 0);
  return buffered < input.fps * targetSec;
}

/**
 * Monotonic high-water mark of the furthest match frame the viewer has actually reached.
 * Keeping the timeline anchored to `liveFrame` instead of the current playhead lets
 * users scrub backward and return forward without shrinking the timeline or spoiling
 * the buffered lookahead ahead of live.
 */
export function computeLiveHighWater(prevLiveFrame: number, currentFrame: number, frameCount: number): number {
  const maxValid = Math.max(0, frameCount - 1);
  return Math.min(maxValid, Math.max(0, prevLiveFrame, currentFrame));
}

/** True when the viewer has scrubbed meaningfully behind their furthest watched moment. */
export function isBehindLiveEdge(frame: number, liveFrame: number, fps: number): boolean {
  return liveFrame - frame > Math.max(1, fps * 1.5);
}

/** Timeline scrubber length clamped to the furthest watched frame (no lookahead spoilers). */
export function computeTimelineExtent(liveFrame: number, frameCount: number): number {
  if (frameCount <= 1) return frameCount;
  return Math.max(2, Math.min(frameCount, Math.ceil(liveFrame + 1)));
}

export interface SubAllowanceSummary {
  used: number;
  queued: number;
  remaining: number;
  max: number;
  canQueueMore: boolean;
}

export function computeSubAllowance(used: number, max: number, queued: number): SubAllowanceSummary {
  const safeMax = Math.max(0, max);
  const safeUsed = Math.max(0, Math.min(safeMax, used));
  const safeQueued = Math.max(0, Math.min(safeMax - safeUsed, queued));
  const remaining = Math.max(0, safeMax - safeUsed - safeQueued);
  return {
    used: safeUsed,
    queued: safeQueued,
    remaining,
    max: safeMax,
    canQueueMore: remaining > 0,
  };
}

/** Swap two pitch slots immutably for in-match drag-and-drop position changes. */
export function swapPitchAssignment<T>(assignment: T[], fromIdx: number, toIdx: number): T[] {
  if (fromIdx === toIdx || fromIdx < 0 || toIdx < 0 || fromIdx >= assignment.length || toIdx >= assignment.length) {
    return assignment;
  }
  const next = [...assignment];
  const tmp = next[fromIdx];
  next[fromIdx] = next[toIdx];
  next[toIdx] = tmp;
  return next;
}

/**
 * Queue or update a substitution pair `(offId, onId)`.
 * If `offId` already has a queued replacement, replaces that queued sub without consuming an extra slot.
 */
export function queueSubPair(
  pairs: [number, number][],
  offId: number,
  onId: number,
  canQueueMore: boolean,
): { pairs: [number, number][]; changed: boolean; reason?: string } {
  if (pairs.some(([, n]) => n === onId)) {
    return { pairs, changed: false, reason: "That substitute is already queued." };
  }
  const existingIdx = pairs.findIndex(([o]) => o === offId);
  if (existingIdx >= 0) {
    const next = pairs.map((p, i) => (i === existingIdx ? ([offId, onId] as [number, number]) : p));
    return { pairs: next, changed: true };
  }
  if (!canQueueMore) {
    return { pairs, changed: false, reason: "No substitutions remaining." };
  }
  return { pairs: [...pairs, [offId, onId]], changed: true };
}

const POS_GROUP: Record<Position, "gk" | "def" | "mid" | "att"> = {
  GK: "gk",
  LB: "def",
  CB: "def",
  RB: "def",
  DM: "mid",
  CM: "mid",
  AM: "mid",
  LW: "att",
  RW: "att",
  ST: "att",
};

const ADJACENT_POSITIONS: Partial<Record<Position, Position[]>> = {
  LB: ["CB", "LW", "DM"],
  RB: ["CB", "RW", "DM"],
  CB: ["LB", "RB", "DM"],
  DM: ["CB", "CM"],
  CM: ["DM", "AM", "LW", "RW"],
  AM: ["CM", "LW", "RW", "ST"],
  LW: ["RW", "AM", "ST", "LB"],
  RW: ["LW", "AM", "ST", "RB"],
  ST: ["LW", "RW", "AM"],
};

export interface LiveSlotFit {
  score: number;
  tier: "natural" | "accomplished" | "makeshift" | "mismatch";
  label: string;
  reason: string;
  rank: number;
}

/**
 * Evaluates live matchday positional suitability for V4 pitch badges and bench sorting.
 */
export function evaluateLiveSlotFit(naturalPos: Position, slotPos: Position): LiveSlotFit {
  if (naturalPos === slotPos) {
    return {
      score: 96,
      tier: "natural",
      label: "Natural",
      reason: `Natural ${slotPos}`,
      rank: 0,
    };
  }
  if ((naturalPos === "GK") !== (slotPos === "GK")) {
    return {
      score: 28,
      tier: "mismatch",
      label: "Out of role",
      reason: `${naturalPos} playing out of position at ${slotPos}`,
      rank: 3,
    };
  }
  if (POS_GROUP[naturalPos] === POS_GROUP[slotPos]) {
    return {
      score: 80,
      tier: "accomplished",
      label: "Can cover",
      reason: `${naturalPos} covering ${slotPos}`,
      rank: 1,
    };
  }
  if (ADJACENT_POSITIONS[naturalPos]?.includes(slotPos)) {
    return {
      score: 68,
      tier: "makeshift",
      label: "Makeshift",
      reason: `${naturalPos} filling in at ${slotPos}`,
      rank: 2,
    };
  }
  return {
    score: 42,
    tier: "mismatch",
    label: "Out of role",
    reason: `${naturalPos} unfamiliar at ${slotPos}`,
    rank: 3,
  };
}

export interface QueuedTouchlineCounts {
  subs: number;
  shapeChanged: boolean;
  roleEdits: number;
  instrChanged: boolean;
}

/** Formats a crisp human-readable summary for the unified Touchline action bar. */
export function formatQueuedTouchlineSummary(c: QueuedTouchlineCounts): string {
  const parts: string[] = [];
  if (c.subs > 0) parts.push(`${c.subs} ${c.subs === 1 ? "sub" : "subs"}`);
  if (c.shapeChanged) parts.push("shape");
  if (c.roleEdits > 0) parts.push(`${c.roleEdits} ${c.roleEdits === 1 ? "role" : "roles"}`);
  if (c.instrChanged) parts.push("instructions");
  if (parts.length === 0) return "All live tactics synced with the pitch";
  return `${parts.join(" · ")} queued`;
}

export type TouchlineDragSource =
  | { kind: "slot"; index: number; playerId: number }
  | { kind: "bench"; id: number };

export type TouchlineDropTarget =
  | { kind: "slot"; index: number; playerId: number | null }
  | { kind: "bench"; id: number };

export type TouchlineDropAction =
  | { kind: "swap"; fromIndex: number; toIndex: number }
  | { kind: "sub"; offId: number; onId: number }
  | null;

/** Encodes a live touchline drag source into text/plain for Tauri WebView2 reliability. */
export function encodeTouchlineDragText(src: TouchlineDragSource): string {
  return src.kind === "slot" ? `slot:${src.index}:${src.playerId}` : `bench:${src.id}`;
}

/** Parses a text/plain drag payload back into a typed TouchlineDragSource. */
export function decodeTouchlineDragText(raw: string | null | undefined): TouchlineDragSource | null {
  if (!raw) return null;
  const trimmed = raw.trim();
  if (trimmed.startsWith("slot:")) {
    const parts = trimmed.split(":");
    if (parts.length !== 3) return null;
    const index = Number(parts[1]);
    const playerId = Number(parts[2]);
    if (Number.isInteger(index) && index >= 0 && Number.isInteger(playerId)) {
      return { kind: "slot", index, playerId };
    }
    return null;
  }
  if (trimmed.startsWith("bench:")) {
    const id = Number(trimmed.slice("bench:".length));
    if (Number.isInteger(id)) {
      return { kind: "bench", id };
    }
  }
  return null;
}

/**
 * Resolves a live touchline drag-and-drop operation into either a starter position swap
 * (pitch <-> pitch, XI <-> XI, pitch <-> XI) or a substitution (bench -> starter OR starter -> bench).
 */
export function resolveTouchlineDrop(
  src: TouchlineDragSource | null,
  target: TouchlineDropTarget,
): TouchlineDropAction {
  if (!src) return null;
  if (src.kind === "slot" && target.kind === "slot") {
    if (src.index === target.index) return null;
    return { kind: "swap", fromIndex: src.index, toIndex: target.index };
  }
  if (src.kind === "bench" && target.kind === "slot") {
    if (target.playerId == null) return null;
    return { kind: "sub", offId: target.playerId, onId: src.id };
  }
  if (src.kind === "slot" && target.kind === "bench") {
    return { kind: "sub", offId: src.playerId, onId: target.id };
  }
  return null;
}

