export interface PitchSlotInput {
  x: number;
  y: number;
  position: string;
}

export interface PitchSlotLayout {
  leftPct: number;
  topPct: number;
  isGk: boolean;
}

function clamp(v: number, lo: number, hi: number): number {
  return Math.max(lo, Math.min(hi, v));
}

/**
 * Normalizes engine tactical slot coordinates (which cluster around x=0.06..0.78)
 * onto a full-width horizontal broadcast pitch (left-to-right attack),
 * anchoring the goalkeeper near the left goal area and spreading outfield lines
 * evenly across 25%..86% width without label overlaps.
 */
export function layoutOverviewPitchSlots(slots: readonly PitchSlotInput[]): PitchSlotLayout[] {
  if (slots.length === 0) return [];

  const isGkFlags = slots.map((s) => s.position === "GK" || s.x <= 0.11);
  const outfieldX = slots.filter((_, i) => !isGkFlags[i]).map((s) => s.x);
  const outfieldY = slots.filter((_, i) => !isGkFlags[i]).map((s) => s.y);

  const minX = outfieldX.length ? Math.min(...outfieldX) : 0.22;
  const maxX = outfieldX.length ? Math.max(...outfieldX) : 0.78;
  const spanX = maxX - minX;

  const minY = outfieldY.length ? Math.min(...outfieldY) : 0.12;
  const maxY = outfieldY.length ? Math.max(...outfieldY) : 0.88;
  const spanY = maxY - minY;

  const points: PitchSlotLayout[] = slots.map((slot, idx) => {
    const isGk = isGkFlags[idx];
    if (isGk) {
      return {
        leftPct: 9.5,
        topPct: clamp(slot.y * 100, 38, 62),
        isGk: true,
      };
    }

    const normX = spanX > 0.04 ? (slot.x - minX) / spanX : 0.5;
    const leftPct = 25 + normX * 61; // 25% .. 86%

    let topPct: number;
    if (spanY > 0.15 && (minY > 0.16 || maxY < 0.84)) {
      const normY = (slot.y - minY) / spanY;
      topPct = 14 + normY * 72; // 14% .. 86%
    } else {
      topPct = clamp(12 + slot.y * 76, 13, 87);
    }

    return { leftPct, topPct, isGk: false };
  });

  // Gentle deterministic collision nudge so adjacent jerseys + nameplates stay readable.
  const minDx = 11.5;
  const minDy = 15.5;
  for (let pass = 0; pass < 4; pass++) {
    for (let i = 0; i < points.length; i++) {
      for (let j = i + 1; j < points.length; j++) {
        const a = points[i];
        const b = points[j];
        if (a.isGk || b.isGk) continue;
        const dx = b.leftPct - a.leftPct;
        const dy = b.topPct - a.topPct;
        if (Math.abs(dx) < minDx && Math.abs(dy) < minDy) {
          const pushY = (minDy - Math.abs(dy)) * 0.45;
          if (dy >= 0) {
            a.topPct = clamp(a.topPct - pushY, 12, 88);
            b.topPct = clamp(b.topPct + pushY, 12, 88);
          } else {
            a.topPct = clamp(a.topPct + pushY, 12, 88);
            b.topPct = clamp(b.topPct - pushY, 12, 88);
          }
        }
      }
    }
  }

  return points.map((p) => ({
    ...p,
    leftPct: Math.round(p.leftPct * 10) / 10,
    topPct: Math.round(p.topPct * 10) / 10,
  }));
}

/**
 * Picks a high-contrast goalkeeper jersey colour that never clashes with the outfield kit.
 */
export function gkKitColours(clubPrimary: string): { primary: string; secondary: string } {
  const hex = clubPrimary.replace("#", "").trim();
  if (hex.length === 6) {
    const r = parseInt(hex.slice(0, 2), 16);
    const g = parseInt(hex.slice(2, 4), 16);
    const b = parseInt(hex.slice(4, 6), 16);
    // If outfield kit is yellow/amber/gold, dress GK in crisp emerald-teal; otherwise high-vis amber-gold.
    if (r > 180 && g > 140 && b < 110) {
      return { primary: "#10b981", secondary: "#064e3b" };
    }
  }
  return { primary: "#f59e0b", secondary: "#1e293b" };
}

/**
 * Picks crisp text colour (#ffffff or #0b1020) for jersey numbers over a kit primary colour.
 */
export function jerseyNumberInk(hexColor: string): string {
  const hex = hexColor.replace("#", "").trim();
  if (hex.length !== 6) return "#ffffff";
  const r = parseInt(hex.slice(0, 2), 16);
  const g = parseInt(hex.slice(2, 4), 16);
  const b = parseInt(hex.slice(4, 6), 16);
  const lum = (0.299 * r + 0.587 * g + 0.114 * b) / 255;
  return lum > 0.62 ? "#0b1020" : "#ffffff";
}
