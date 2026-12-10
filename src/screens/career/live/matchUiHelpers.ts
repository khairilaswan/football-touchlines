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

export type CanonicalTouchTab = "talk" | "tactics" | "subs" | "plan" | "analysis";
export type AnyTouchTab = CanonicalTouchTab | "in" | "transition" | "out" | "roles" | "shape";

/**
 * Normalize legacy tab names into the canonical touchline tabs.
 * Tactics and Substitutions are intentionally kept separate so each workspace has room to breathe.
 */
export function normalizeTouchTab(tab: AnyTouchTab, hasTalk = true): CanonicalTouchTab {
  if (tab === "talk") return hasTalk ? "talk" : "tactics";
  if (tab === "subs" || tab === "plan" || tab === "analysis") return tab;
  return "tactics";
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
