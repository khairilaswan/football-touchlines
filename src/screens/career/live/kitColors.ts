export type Rgb = [number, number, number];

export function hexToRgb(hex: string): Rgb | null {
  const clean = hex.trim().replace(/^#/, "");
  if (clean.length === 3) {
    const r = parseInt(clean[0] + clean[0], 16);
    const g = parseInt(clean[1] + clean[1], 16);
    const b = parseInt(clean[2] + clean[2], 16);
    if (Number.isNaN(r) || Number.isNaN(g) || Number.isNaN(b)) return null;
    return [r, g, b];
  }
  if (clean.length !== 6) return null;
  const v = parseInt(clean, 16);
  if (Number.isNaN(v)) return null;
  return [(v >> 16) & 255, (v >> 8) & 255, v & 255];
}

/** Perceptual RGB distance (redmean formula, range ~0..765). */
export function perceptualDistance(a: string, b: string): number {
  const x = hexToRgb(a);
  const y = hexToRgb(b);
  if (!x || !y) return 999;
  const rMean = (x[0] + y[0]) / 2;
  const dr = x[0] - y[0];
  const dg = x[1] - y[1];
  const db = x[2] - y[2];
  return Math.sqrt(
    (2 + rMean / 256) * dr * dr +
      4 * dg * dg +
      (2 + (255 - rMean) / 256) * db * db,
  );
}

/** Convert RGB (0..255) to HSL: hue in [0, 360), sat & lum in [0, 1]. */
export function rgbToHsl([r0, g0, b0]: Rgb): [number, number, number] {
  const r = r0 / 255;
  const g = g0 / 255;
  const b = b0 / 255;
  const max = Math.max(r, g, b);
  const min = Math.min(r, g, b);
  const l = (max + min) / 2;
  const d = max - min;
  if (d < 1e-6) return [0, 0, l];
  const s = l > 0.5 ? d / (2 - max - min) : d / (max + min);
  let h = 0;
  if (max === r) h = ((g - b) / d + (g < b ? 6 : 0)) * 60;
  else if (max === g) h = ((b - r) / d + 2) * 60;
  else h = ((r - g) / d + 4) * 60;
  return [h, s, l];
}

function hueDiff(h1: number, h2: number): number {
  const diff = Math.abs(h1 - h2) % 360;
  return diff > 180 ? 360 - diff : diff;
}

/** True when a colour blends into the green pitch grass. */
export function isPitchGreen(hex: string): boolean {
  const c = hexToRgb(hex);
  if (!c) return false;
  const [h, s, l] = rgbToHsl(c);
  return h >= 85 && h <= 160 && s >= 0.28 && l >= 0.16 && l <= 0.62;
}

/**
 * True when two kit colours are too close to tell apart cleanly on the 2D pitch.
 * Uses perceptual RGB distance plus same-hue-family and neutral-luminance guards.
 */
export function kitsClash(a: string, b: string): boolean {
  if (perceptualDistance(a, b) < 170) return true;
  const ra = hexToRgb(a);
  const rb = hexToRgb(b);
  if (!ra || !rb) return false;
  const [ha, sa, la] = rgbToHsl(ra);
  const [hb, sb, lb] = rgbToHsl(rb);
  // Both clearly chromatic in the same hue family (e.g. bright red vs crimson red).
  if (sa >= 0.28 && sb >= 0.28 && hueDiff(ha, hb) <= 28 && Math.abs(la - lb) < 0.26) {
    return true;
  }
  // Both near-neutral (whites, greys, blacks) with similar lightness.
  if (sa < 0.18 && sb < 0.18 && Math.abs(la - lb) < 0.28) {
    return true;
  }
  return false;
}

const FALLBACK_KITS: readonly [string, string][] = [
  ["#f8fafc", "#111827"],
  ["#facc15", "#111827"],
  ["#1d4ed8", "#ffffff"],
  ["#111827", "#f8fafc"],
  ["#7c3aed", "#ffffff"],
  ["#ea580c", "#111827"],
];

/**
 * Pick an unambiguous away kit (primary + trim) against the home primary kit.
 * Prefers away primary, then away secondary (inverted), then a high-contrast
 * fallback that neither clashes with the home kit nor blends into pitch grass.
 */
export function resolveAwayKit(
  homePrimary: string,
  awayPrimary: string,
  awaySecondary: string,
): { primary: string; secondary: string } {
  const candidates: [string, string][] = [
    [awayPrimary, awaySecondary],
    [awaySecondary, awayPrimary],
    ...FALLBACK_KITS.map(([p, s]): [string, string] => [p, s]),
  ];

  // First pass: avoid home clash AND avoid pitch green (except if away primary was explicitly chosen non-clashing? Actually prefer non-green fallback when clashing).
  if (!kitsClash(homePrimary, awayPrimary)) {
    return { primary: awayPrimary, secondary: awaySecondary };
  }

  for (const [p, s] of candidates.slice(1)) {
    if (!kitsClash(homePrimary, p) && !isPitchGreen(p)) {
      const trim = kitsClash(p, s) ? (p === "#f8fafc" || p === "#ffffff" ? "#111827" : "#ffffff") : s;
      return { primary: p, secondary: trim };
    }
  }

  return { primary: "#f8fafc", secondary: "#111827" };
}
