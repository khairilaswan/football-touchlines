// The Match lab's pitch: players and ball from replay frames, with overlays
// worked out from the frames (defensive lines, the block, team shape,
// trails, names) and the moments the lab bookmarked.
import { useEffect, useRef } from "react";
import { drawPitch, fitPitch, pxScale } from "../../screens/career/live/pitchDraw";

export interface Overlays {
  lines: boolean;
  block: boolean;
  trails: boolean;
  names: boolean;
  numbers: boolean;
}

export const DEFAULT_OVERLAYS: Overlays = { lines: true, block: false, trails: false, names: false, numbers: true };

function hull(points: [number, number][]): [number, number][] {
  const p = [...points].sort((a, b) => a[0] - b[0] || a[1] - b[1]);
  if (p.length < 3) return p;
  const cross = (o: [number, number], a: [number, number], b: [number, number]) => (a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0]);
  const lower: [number, number][] = [];
  for (const q of p) {
    while (lower.length >= 2 && cross(lower[lower.length - 2], lower[lower.length - 1], q) <= 0) lower.pop();
    lower.push(q);
  }
  const upper: [number, number][] = [];
  for (let i = p.length - 1; i >= 0; i--) {
    const q = p[i];
    while (upper.length >= 2 && cross(upper[upper.length - 2], upper[upper.length - 1], q) <= 0) upper.pop();
    upper.push(q);
  }
  upper.pop();
  lower.pop();
  return lower.concat(upper);
}

/** Text colour that reads on a kit colour. */
function ink(hex: string): string {
  const m = /^#?([0-9a-f]{6})$/i.exec(hex.trim());
  if (!m) return "#111";
  const n = parseInt(m[1], 16);
  const l = (0.299 * ((n >> 16) & 255) + 0.587 * ((n >> 8) & 255) + 0.114 * (n & 255)) / 255;
  return l > 0.6 ? "#111" : "#fff";
}

export function slotPos(frame: number[] | null, k: number): [number, number] | null {
  if (!frame) return null;
  const x = frame[3 + 2 * k];
  const y = frame[4 + 2 * k];
  if (x === -1 && y === -1) return null;
  return [x / 10, y / 10];
}

/** Team shape from one frame: length, width, defensive line, in metres. */
export function shapeOf(frame: number[] | null, team: 0 | 1, L: number) {
  if (!frame) return null;
  const gk = slotPos(frame, team * 11);
  const pts: [number, number][] = [];
  for (let k = 1; k < 11; k++) {
    const q = slotPos(frame, team * 11 + k);
    if (q) pts.push(q);
  }
  if (pts.length < 3) return null;
  const xs = pts.map((p) => p[0]);
  const ys = pts.map((p) => p[1]);
  const defendsLeft = gk ? gk[0] < L / 2 : team === 0;
  const line = defendsLeft ? Math.min(...xs) : Math.max(...xs);
  return { length: Math.max(...xs) - Math.min(...xs), width: Math.max(...ys) - Math.min(...ys), line, lineHeight: defendsLeft ? line : L - line, pts, defendsLeft };
}

export default function LabPitch({
  frame,
  trail,
  pitch,
  kits,
  numbers,
  names,
  overlays,
  width,
  highlight,
  caption,
}: {
  frame: number[] | null;
  /** Earlier frames, oldest first, for trails. */
  trail?: number[][];
  pitch: [number, number];
  kits: [[string, string], [string, string]];
  /** Shirt number in each of the 22 slots. */
  numbers?: (number | null)[];
  names?: (string | null)[];
  overlays: Overlays;
  width: number;
  /** A slot to ring (a bookmarked player). */
  highlight?: number | null;
  caption?: string;
}) {
  const canvas = useRef<HTMLCanvasElement>(null);
  const [L, W] = pitch;
  const { cssW, cssH } = fitPitch(width, width * 0.7, L, W);

  useEffect(() => {
    const el = canvas.current;
    if (!el) return;
    const dpr = window.devicePixelRatio || 1;
    el.width = cssW * dpr;
    el.height = cssH * dpr;
    const ctx = el.getContext("2d");
    if (!ctx) return;
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    drawPitch(ctx, cssW, cssH, L, W);
    if (!frame) return;
    const { sx, sy, ox, oy } = pxScale(cssW, cssH, L, W);
    const px = (x: number) => ox + x * sx;
    const py = (y: number) => oy + y * sy;
    const r = Math.max(4.5, cssW / 105);
    const colours = [kits[0][0] || "#d33", kits[1][0] || "#33d"];

    // Trails under everything.
    if (overlays.trails && trail && trail.length > 1) {
      for (let k = 0; k < 22; k++) {
        ctx.beginPath();
        let started = false;
        for (const f of trail) {
          const q = slotPos(f, k);
          if (!q) continue;
          if (!started) ctx.moveTo(px(q[0]), py(q[1]));
          else ctx.lineTo(px(q[0]), py(q[1]));
          started = true;
        }
        ctx.strokeStyle = colours[k < 11 ? 0 : 1];
        ctx.globalAlpha = 0.35;
        ctx.lineWidth = 1.5;
        ctx.stroke();
        ctx.globalAlpha = 1;
      }
      ctx.beginPath();
      trail.forEach((f, i) => (i === 0 ? ctx.moveTo(px(f[0] / 10), py(f[1] / 10)) : ctx.lineTo(px(f[0] / 10), py(f[1] / 10))));
      ctx.strokeStyle = "rgba(255,255,255,0.55)";
      ctx.lineWidth = 1.2;
      ctx.stroke();
    }

    for (const t of [0, 1] as const) {
      const s = shapeOf(frame, t, L);
      if (!s) continue;
      if (overlays.block) {
        const h = hull(s.pts);
        ctx.beginPath();
        h.forEach((q, i) => (i === 0 ? ctx.moveTo(px(q[0]), py(q[1])) : ctx.lineTo(px(q[0]), py(q[1]))));
        ctx.closePath();
        ctx.fillStyle = colours[t];
        ctx.globalAlpha = 0.13;
        ctx.fill();
        ctx.globalAlpha = 0.6;
        ctx.strokeStyle = colours[t];
        ctx.lineWidth = 1.4;
        ctx.stroke();
        ctx.globalAlpha = 1;
      }
      if (overlays.lines) {
        ctx.save();
        ctx.setLineDash([5, 5]);
        ctx.strokeStyle = colours[t];
        ctx.lineWidth = 1.6;
        ctx.globalAlpha = 0.75;
        ctx.beginPath();
        ctx.moveTo(px(s.line), py(0) + 2);
        ctx.lineTo(px(s.line), py(W) - 2);
        ctx.stroke();
        ctx.restore();
        ctx.fillStyle = "rgba(0,0,0,0.55)";
        const label = `${s.lineHeight.toFixed(0)} m · ${s.length.toFixed(0)}×${s.width.toFixed(0)}`;
        ctx.font = "600 10px system-ui, sans-serif";
        const tw = ctx.measureText(label).width;
        const lx = Math.min(Math.max(px(s.line) - tw / 2 - 3, 2), cssW - tw - 8);
        const ly = t === 0 ? py(0) - 3 - 13 : py(W) + 3;
        ctx.fillRect(lx, ly, tw + 6, 13);
        ctx.fillStyle = "#fff";
        ctx.fillText(label, lx + 3, ly + 10);
      }
    }

    // Players.
    for (let k = 0; k < 22; k++) {
      const q = slotPos(frame, k);
      if (!q) continue;
      const t = k < 11 ? 0 : 1;
      const keeper = k % 11 === 0;
      const fill = keeper ? kits[t][1] || "#ddd" : colours[t];
      const x = px(q[0]),
        y = py(q[1]);
      ctx.beginPath();
      ctx.arc(x, y, r, 0, Math.PI * 2);
      ctx.fillStyle = fill;
      ctx.fill();
      ctx.lineWidth = 1.2;
      ctx.strokeStyle = "rgba(0,0,0,0.6)";
      ctx.stroke();
      if (highlight === k) {
        ctx.beginPath();
        ctx.arc(x, y, r * 1.6, 0, Math.PI * 2);
        ctx.strokeStyle = "#ffd54a";
        ctx.lineWidth = 2.5;
        ctx.stroke();
      }
      const n = numbers?.[k];
      if (overlays.numbers && n != null) {
        ctx.fillStyle = ink(fill);
        ctx.font = `700 ${Math.round(r * 1.05)}px system-ui, sans-serif`;
        ctx.textAlign = "center";
        ctx.textBaseline = "middle";
        ctx.fillText(String(n), x, y + 0.5);
        ctx.textAlign = "start";
        ctx.textBaseline = "alphabetic";
      }
      const name = names?.[k];
      if (overlays.names && name) {
        ctx.font = "600 10px system-ui, sans-serif";
        const tw = ctx.measureText(name).width;
        ctx.fillStyle = "rgba(0,0,0,0.5)";
        ctx.fillRect(x - tw / 2 - 2, y + r + 2, tw + 4, 12);
        ctx.fillStyle = "#fff";
        ctx.fillText(name, x - tw / 2, y + r + 11);
      }
    }

    // Ball (bigger when it is up in the air, with a shadow on the grass).
    const bx = px(frame[0] / 10),
      by = py(frame[1] / 10),
      bh = frame[2] / 10;
    if (bh > 0.3) {
      ctx.beginPath();
      ctx.ellipse(bx + bh * 0.6, by + bh * 0.4, r * 0.5, r * 0.32, 0, 0, Math.PI * 2);
      ctx.fillStyle = "rgba(0,0,0,0.28)";
      ctx.fill();
    }
    ctx.beginPath();
    ctx.arc(bx, by, Math.max(2.6, r * 0.5) + Math.min(5, bh * 0.45), 0, Math.PI * 2);
    ctx.fillStyle = "#fff";
    ctx.fill();
    ctx.strokeStyle = "#111";
    ctx.lineWidth = 1;
    ctx.stroke();
  }, [frame, trail, cssW, cssH, L, W, kits, numbers, names, overlays, highlight]);

  return (
    <figure className="lab-pitch">
      <canvas ref={canvas} style={{ width: cssW, height: cssH }} />
      {caption && <figcaption className="muted small">{caption}</figcaption>}
    </figure>
  );
}
