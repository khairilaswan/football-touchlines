export interface OverlaySettingsSnapshot {
  cameraMode: "full" | "zoom";
  scaleView: "broadcast" | "realistic";
  nameMode: "auto" | "all" | "off";
  hasLiveHeat: boolean;
  blockView: "off" | "lines" | "mine" | "theirs" | "both";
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
