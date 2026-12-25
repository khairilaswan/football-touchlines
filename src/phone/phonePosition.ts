export interface PhoneFabPoint {
  x: number;
  y: number;
}

export interface ViewportSize {
  width: number;
  height: number;
}

export interface ElementSize {
  width: number;
  height: number;
}

export const PHONE_FAB_STORAGE_KEY = "fsw.phoneFabPos.v1";
export const PHONE_FAB_DRAG_THRESHOLD_PX = 5;
export const PHONE_FAB_EDGE_MARGIN_PX = 12;

function clamp(v: number, min: number, max: number): number {
  return Math.max(min, Math.min(max, v));
}

/**
 * Clamps a floating Phone button's top-left viewport coordinates so the entire
 * control always stays reachable inside the visible viewport.
 */
export function clampPhoneFabPosition(
  pos: PhoneFabPoint,
  el: ElementSize,
  viewport: ViewportSize,
  margin: number = PHONE_FAB_EDGE_MARGIN_PX,
): PhoneFabPoint {
  const safeW = Math.max(1, el.width);
  const safeH = Math.max(1, el.height);
  const maxX = Math.max(margin, viewport.width - safeW - margin);
  const maxY = Math.max(margin, viewport.height - safeH - margin);
  return {
    x: Math.round(clamp(pos.x, margin, maxX)),
    y: Math.round(clamp(pos.y, margin, maxY)),
  };
}

/**
 * Distinguishes an intentional drag from a normal click / tap jitter.
 */
export function hasExceededPhoneDragThreshold(
  start: PhoneFabPoint,
  current: PhoneFabPoint,
  thresholdPx: number = PHONE_FAB_DRAG_THRESHOLD_PX,
): boolean {
  return Math.hypot(current.x - start.x, current.y - start.y) >= thresholdPx;
}

/**
 * Parses a persisted JSON string from localStorage, rejecting malformed or non-finite values.
 */
export function parseStoredPhoneFabPosition(raw: string | null | undefined): PhoneFabPoint | null {
  if (!raw) return null;
  try {
    const parsed = JSON.parse(raw) as unknown;
    if (
      parsed &&
      typeof parsed === "object" &&
      "x" in parsed &&
      "y" in parsed &&
      typeof (parsed as { x: unknown }).x === "number" &&
      typeof (parsed as { y: unknown }).y === "number" &&
      Number.isFinite((parsed as { x: number }).x) &&
      Number.isFinite((parsed as { y: number }).y)
    ) {
      return {
        x: Math.round((parsed as { x: number }).x),
        y: Math.round((parsed as { y: number }).y),
      };
    }
  } catch {
    // Ignore corrupted storage entries
  }
  return null;
}

export function loadStoredPhoneFabPosition(storage?: Pick<Storage, "getItem"> | null): PhoneFabPoint | null {
  const target = storage ?? (typeof window !== "undefined" ? window.localStorage : null);
  if (!target) return null;
  try {
    return parseStoredPhoneFabPosition(target.getItem(PHONE_FAB_STORAGE_KEY));
  } catch {
    return null;
  }
}

export function saveStoredPhoneFabPosition(
  pos: PhoneFabPoint | null,
  storage?: Pick<Storage, "setItem" | "removeItem"> | null,
): void {
  const target = storage ?? (typeof window !== "undefined" ? window.localStorage : null);
  if (!target) return;
  try {
    if (pos === null) {
      target.removeItem(PHONE_FAB_STORAGE_KEY);
    } else {
      target.setItem(PHONE_FAB_STORAGE_KEY, JSON.stringify({ x: Math.round(pos.x), y: Math.round(pos.y) }));
    }
  } catch {
    // Ignore quota / privacy mode storage errors
  }
}
