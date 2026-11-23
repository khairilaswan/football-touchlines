import { useEffect, useRef } from "react";
import type { Id } from "../../../types";
import { drawPitch, fitPitch, pxScale } from "./pitchDraw";

/** Columns and rows of the heat grid across the pitch. */
const COLS = 21,
  ROWS = 14;

/**
 * Where a player (or a whole side) has been, from the picture so far. Each
 * sample adds to the grid cell the player is in; `slotOf` says which player
 * fills each of the 22 slots at a frame, so substitutions are followed.
 */
export function heatGrid({
  data,
  fl,
  total,
  fps,
  L,
  W,
  playerAt,
  pick,
  from = 0,
}: {
  /** First frame counted (for "the last 15 minutes"). */
  from?: number;
  data: Int16Array | number[];
  fl: number;
  total: number;
  fps: number;
  L: number;
  W: number;
  /** Who fills slot k at a frame. */
  playerAt: (frame: number, k: number) => Id | undefined;
  /** Whether a player counts for this heat map. */
  pick: (id: Id | undefined, k: number) => boolean;
}): Float32Array {
  const grid = new Float32Array(COLS * ROWS);
  const step = Math.max(1, Math.round(fps / 2));
  for (let f = Math.max(0, Math.floor(from)); f < total; f += step) {
    const base = f * fl;
    for (let k = 0; k < 22; k++) {
      const x = data[base + 3 + 2 * k],
        y = data[base + 4 + 2 * k];
      if (x < 0 && y < 0) continue;
      if (!pick(playerAt(f, k), k)) continue;
      const col = Math.min(COLS - 1, Math.max(0, Math.floor(((x / 10) / L) * COLS)));
      const row = Math.min(ROWS - 1, Math.max(0, Math.floor(((y / 10) / W) * ROWS)));
      grid[row * COLS + col] += 1;
    }
  }
  return grid;
}

/** Heat colours: transparent, through yellow, to red. */
function colour(t: number): string {
  const a = Math.min(0.85, t * 0.9);
  if (t < 0.5) return `rgba(255, ${Math.round(220 - t * 120)}, 40, ${a})`;
  return `rgba(${Math.round(200 + (t - 0.5) * 110)}, ${Math.round(160 - (t - 0.5) * 300)}, 30, ${a})`;
}

/**
 * Paints a heat grid straight onto the match pitch (live heat), turned
 * round when the teams have changed ends.
 */
export function paintHeat(ctx: CanvasRenderingContext2D, grid: Float32Array, sx: number, sy: number, ox: number, oy: number, L: number, W: number, flip: boolean) {
  let max = 0;
  for (const v of grid) max = Math.max(max, v);
  if (max <= 0) return;
  const cw = (L / COLS) * sx,
    ch = (W / ROWS) * sy;
  ctx.save();
  ctx.globalAlpha = 0.7;
  for (let r = 0; r < ROWS; r++)
    for (let q = 0; q < COLS; q++) {
      let v = 0;
      for (let dr = -1; dr <= 1; dr++)
        for (let dq = -1; dq <= 1; dq++) {
          const rr = r + dr,
            qq = q + dq;
          if (rr < 0 || qq < 0 || rr >= ROWS || qq >= COLS) continue;
          v += grid[rr * COLS + qq] * (dr === 0 && dq === 0 ? 1 : 0.5);
        }
      const t = Math.min(1, Math.sqrt(v / (max * 1.5)));
      if (t < 0.06) continue;
      const qq = flip ? COLS - 1 - q : q,
        rr = flip ? ROWS - 1 - r : r;
      ctx.fillStyle = colour(t);
      ctx.fillRect(ox + qq * cw, oy + rr * ch, cw + 0.5, ch + 0.5);
    }
  ctx.restore();
}

export default function Heatmap({ grid, L, W, width }: { grid: Float32Array; L: number; W: number; width: number }) {
  const canvas = useRef<HTMLCanvasElement>(null);
  useEffect(() => {
    const c = canvas.current;
    if (!c) return;
    const ctx = c.getContext("2d");
    if (!ctx) return;
    const maxH = Math.round(width * 0.7);
    const { cssW, cssH } = fitPitch(width, maxH, L, W);
    const dpr = window.devicePixelRatio || 1;
    c.width = Math.round(cssW * dpr);
    c.height = Math.round(cssH * dpr);
    c.style.width = `${cssW}px`;
    c.style.height = `${cssH}px`;
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    drawPitch(ctx, cssW, cssH, L, W);
    const { sx, sy, ox, oy } = pxScale(cssW, cssH, L, W);
    let max = 0;
    for (const v of grid) max = Math.max(max, v);
    if (max <= 0) return;
    // Smooth each cell a little so the picture reads as an area, not squares.
    const cw = (L / COLS) * sx,
      ch = (W / ROWS) * sy;
    for (let r = 0; r < ROWS; r++)
      for (let q = 0; q < COLS; q++) {
        let v = 0;
        for (let dr = -1; dr <= 1; dr++)
          for (let dq = -1; dq <= 1; dq++) {
            const rr = r + dr,
              qq = q + dq;
            if (rr < 0 || qq < 0 || rr >= ROWS || qq >= COLS) continue;
            v += grid[rr * COLS + qq] * (dr === 0 && dq === 0 ? 1 : 0.5);
          }
        const t = Math.min(1, Math.sqrt(v / (max * 1.5)));
        if (t < 0.04) continue;
        ctx.fillStyle = colour(t);
        ctx.fillRect(ox + q * cw, oy + r * ch, cw + 0.5, ch + 0.5);
      }
  }, [grid, L, W, width]);
  return <canvas ref={canvas} aria-label="Heat map" />;
}

/**
 * Who fills each slot over time. Build once; the returned lookup must be
 * called with frames in increasing order.
 */
export function slotTracker(start: Id[], subs: { frame: number; off: Id; on: Id }[]): (frame: number, k: number) => Id | undefined {
  const changes: { frame: number; id: Id }[][] = start.map((id) => [{ frame: -1, id }]);
  const current = [...start];
  for (const s of [...subs].sort((a, b) => a.frame - b.frame)) {
    const k = current.indexOf(s.off);
    if (k < 0) continue;
    current[k] = s.on;
    changes[k].push({ frame: s.frame, id: s.on });
  }
  const cursor = start.map(() => 0);
  return (frame, k) => {
    const list = changes[k];
    if (!list) return undefined;
    while (cursor[k] + 1 < list.length && list[cursor[k] + 1].frame <= frame) cursor[k]++;
    return list[cursor[k]].id;
  };
}
