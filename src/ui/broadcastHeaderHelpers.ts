/** Pure helpers for Super Sunday Broadcast entity headers (Club, League, Player). */

export type PositionTone = "gk" | "def" | "mid" | "att";
export type RatingDisplayScale = "100" | "20";

export function clampPercent(value: number): number {
  if (!Number.isFinite(value)) return 0;
  return Math.max(0, Math.min(100, Math.round(value)));
}

/** Converts a numeric rating on `[0, max]` into half-star steps between 0.5 and 5.0. */
export function scoreToHalfStars(score: number, max = 100): number {
  if (!Number.isFinite(score) || max <= 0) return 0.5;
  const normalized = Math.max(0, Math.min(1, score / max));
  const raw = Math.max(0.5, Math.min(5, normalized * 5));
  return Math.round(raw * 2) / 2;
}

/** Maps a 0-100 reputation score into broadcast reputation tiers. */
export function reputationLabel(score: number): string {
  if (score >= 85) return "Worldwide";
  if (score >= 70) return "Continental";
  if (score >= 50) return "National";
  if (score >= 30) return "Regional";
  return "Local";
}

/** Classifies a football position code into a broadcast colour lane. */
export function positionGroupTone(pos: string): PositionTone {
  const code = pos.trim().toUpperCase();
  if (code === "GK") return "gk";
  if (["DM", "CM", "AM", "LM", "RM", "MID", "M ("].some((k) => code.startsWith(k)) || code === "M") {
    return "mid";
  }
  if (["LB", "CB", "RB", "LWB", "RWB", "DEF", "D ("].some((k) => code.startsWith(k)) || code === "D") {
    return "def";
  }
  return "att";
}

export interface AbilityReadout {
  label: string;
  pct: number;
  rangeMinPct?: number;
  rangeMaxPct?: number;
  isRange: boolean;
}

function scaleScore(value100: number, scale: RatingDisplayScale): number {
  const clamped = Math.max(1, Math.min(100, Math.round(value100)));
  if (scale === "20") {
    return Math.max(1, Math.min(20, Math.round(clamped / 5)));
  }
  return clamped;
}

/** Formats an ability meter value (or scouted fog-of-war range) for display. */
export function formatAbilityReadout(
  value100: number,
  scale: RatingDisplayScale,
  range?: [number, number] | null,
): AbilityReadout {
  if (range && range[0] !== range[1]) {
    const lo = Math.min(range[0], range[1]);
    const hi = Math.max(range[0], range[1]);
    const mid = (lo + hi) / 2;
    return {
      label: `${scaleScore(lo, scale)}–${scaleScore(hi, scale)}`,
      pct: clampPercent(mid),
      rangeMinPct: clampPercent(lo),
      rangeMaxPct: clampPercent(hi),
      isRange: true,
    };
  }
  const shown = scaleScore(value100, scale);
  return {
    label: String(shown),
    pct: clampPercent(value100),
    isRange: false,
  };
}

/** Validates a 6-digit hex colour for entity floodlight tinting, falling back to electric cyan. */
export function normalizeTintHex(hex?: string | null, fallback = "#00e5ff"): string {
  if (!hex) return fallback;
  const trimmed = hex.trim();
  if (/^#[0-9a-fA-F]{6}$/.test(trimmed)) return trimmed;
  if (/^#[0-9a-fA-F]{3}$/.test(trimmed)) {
    const [, r, g, b] = trimmed;
    return `#${r}${r}${g}${g}${b}${b}`;
  }
  return fallback;
}
