import type { CSSProperties } from "react";

function rgb(hex: string): [number, number, number] | null {
  const m = /^#?([0-9a-f]{3}|[0-9a-f]{6})$/i.exec(hex.trim());
  if (!m) return null;
  let h = m[1];
  if (h.length === 3) h = h.replace(/./g, (c) => c + c);
  const n = parseInt(h, 16);
  return [(n >> 16) & 255, (n >> 8) & 255, n & 255];
}

function luminance([r, g, b]: [number, number, number]) {
  const f = (c: number) => {
    const v = c / 255;
    return v <= 0.03928 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4;
  };
  return 0.2126 * f(r) + 0.7152 * f(g) + 0.0722 * f(b);
}

function shade([r, g, b]: [number, number, number], k: number) {
  const c = (v: number) => Math.max(0, Math.min(255, Math.round(v * k)));
  return `rgb(${c(r)}, ${c(g)}, ${c(b)})`;
}

/**
 * CSS variables for a club's colours: the game header and profile bands are
 * painted with them, the way a manager game dresses each screen in the club's
 * shirt. Text colour is picked for contrast.
 */
export function clubVars(primary: string, secondary?: string): CSSProperties {
  const p = rgb(primary) ?? [40, 60, 50];
  const s = secondary ? rgb(secondary) : null;
  const light = luminance(p) > 0.4;
  return {
    "--club": `rgb(${p.join(", ")})`,
    "--club-deep": shade(p, light ? 0.78 : 0.55),
    "--club-2": s ? `rgb(${s.join(", ")})` : "transparent",
    "--club-text": light ? "#111" : "#fff",
    "--club-soft": light ? "#0000008c" : "#ffffffb3",
  } as CSSProperties;
}
