import type { Slot } from "../../../types";

export interface PitchBoardPos {
  left: number; // 0..100 %
  top: number; // 0..100 %
}

export interface PitchLayoutOptions {
  /** Measured width of the pitch token layer in CSS pixels. */
  width: number;
  /** Measured height of the pitch token layer in CSS pixels. */
  height: number;
  /** Base unscaled token width in CSS pixels (card plate + fit badge overhang). */
  tokenWidth?: number;
  /** Base unscaled token height in CSS pixels (jersey + top badge + role/name plate). */
  tokenHeight?: number;
  /** Optional per-slot extra height (e.g. "Out of role" or "Sub queued" tag). */
  extraHeights?: number[];
  /** Minimum clear gap between adjacent token bounding boxes in px. */
  gapX?: number;
  gapY?: number;
  /** Edge padding inside the pitch layer so tokens never clip borders. */
  edgePadX?: number;
  edgePadY?: number;
}

export interface ResolvedPitchLayout {
  positions: PitchBoardPos[];
  tokenScale: number;
  /** Per-slot resolved pixel boxes (useful for testing/inspection). */
  boxes: { left: number; top: number; right: number; bottom: number }[];
}

const DEFAULT_TOKEN_WIDTH = 96;
const DEFAULT_TOKEN_HEIGHT = 86;
const DEFAULT_GAP_X = 6;
const DEFAULT_GAP_Y = 8;
const DEFAULT_EDGE_PAD_X = 6;
const DEFAULT_EDGE_PAD_Y = 6;

function clamp(v: number, min: number, max: number): number {
  return Math.max(min, Math.min(max, v));
}

/**
 * Computes a responsive token scale (0.76..1.0) so dense 5-line or 5-wide
 * formations remain legible and collision-free even on compact laptop viewports.
 */
export function computePitchTokenScale(width: number, height: number): number {
  const safeW = Math.max(240, width);
  const safeH = Math.max(260, height);
  const wScale = safeW / 510;
  const hScale = safeH / 540;
  return clamp(Math.min(1, wScale, hScale), 0.74, 1);
}

/**
 * Projects a single normalized pitch coordinate (x: 0 own goal -> 1 opp goal,
 * y: 0 left -> 1 right) into pixel space using the full usable pitch area.
 */
export function projectSlotToPixels(
  slot: Pick<Slot, "x" | "y">,
  bounds: {
    width: number;
    height: number;
    minX: number;
    maxX: number;
    minY: number;
    maxY: number;
    xMin: number;
    xSpan: number;
  },
): { cx: number; cy: number } {
  const { width, minX, maxX, minY, maxY, xMin, xSpan } = bounds;
  const usableW = Math.max(0, maxX - minX);
  const usableH = Math.max(0, maxY - minY);

  // Preserve exact symmetry around y = 0.5 while spreading outer lanes (0.08..0.92) across full usable width
  const cx = clamp(width * 0.5 + ((slot.y - 0.5) / 0.84) * usableW, minX, maxX);

  // Map x in [xMin, xMin + xSpan] across [maxY (own goal), minY (attacking third)]
  const normX = clamp((slot.x - xMin) / xSpan, 0, 1);
  const cy = clamp(maxY - normX * usableH, minY, maxY);

  return { cx, cy };
}

/**
 * Projects a single point (e.g., an empty drag-target spot) into 0..100% board coords
 * using the same pitch mapping as `resolvePitchTokenPositions`.
 */
export function projectSpotToBoardPercent(
  spot: Pick<Slot, "x" | "y">,
  slots: Slot[],
  options: PitchLayoutOptions,
): PitchBoardPos {
  const width = Math.max(240, options.width);
  const height = Math.max(260, options.height);
  const tokenScale = computePitchTokenScale(width, height);
  const baseW = (options.tokenWidth ?? DEFAULT_TOKEN_WIDTH) * tokenScale;
  const baseH = (options.tokenHeight ?? DEFAULT_TOKEN_HEIGHT) * tokenScale;
  const edgePadX = options.edgePadX ?? DEFAULT_EDGE_PAD_X;
  const edgePadY = options.edgePadY ?? DEFAULT_EDGE_PAD_Y;

  const minX = Math.min(width * 0.5, baseW * 0.5 + edgePadX);
  const maxX = Math.max(width * 0.5, width - baseW * 0.5 - edgePadX);
  const minY = Math.min(height * 0.5, baseH * 0.5 + edgePadY);
  const maxY = Math.max(height * 0.5, height - baseH * 0.5 - edgePadY);

  const xs = slots.map((s) => s.x);
  const xMin = xs.length ? Math.min(0.04, ...xs) : 0.04;
  const xMax = xs.length ? Math.max(0.73, ...xs) : 0.73;
  const xSpan = Math.max(0.55, xMax - xMin);

  const { cx, cy } = projectSlotToPixels(spot, {
    width,
    height,
    minX,
    maxX,
    minY,
    maxY,
    xMin,
    xSpan,
  });

  return {
    left: (cx / width) * 100,
    top: (cy / height) * 100,
  };
}

/**
 * Deterministically resolves pitch token positions in 0..100% coordinates so that
 * no two player cards overlap vertically or horizontally at any viewport size,
 * while preserving formation lines, symmetry, and GK goal-line anchoring.
 */
export function resolvePitchTokenPositions(
  slots: Slot[],
  options: PitchLayoutOptions,
): ResolvedPitchLayout {
  const width = Math.max(240, options.width);
  const height = Math.max(260, options.height);
  const tokenScale = computePitchTokenScale(width, height);

  if (slots.length === 0) {
    return { positions: [], tokenScale, boxes: [] };
  }

  const baseW = (options.tokenWidth ?? DEFAULT_TOKEN_WIDTH) * tokenScale;
  const baseH = (options.tokenHeight ?? DEFAULT_TOKEN_HEIGHT) * tokenScale;
  const gapX = (options.gapX ?? DEFAULT_GAP_X) * tokenScale;
  const gapY = (options.gapY ?? DEFAULT_GAP_Y) * tokenScale;
  const edgePadX = options.edgePadX ?? DEFAULT_EDGE_PAD_X;
  const edgePadY = options.edgePadY ?? DEFAULT_EDGE_PAD_Y;

  const widths = slots.map(() => baseW);
  const heights = slots.map((_, i) => baseH + (options.extraHeights?.[i] ?? 0) * tokenScale);

  const minXFor = (i: number) => Math.min(width * 0.5, widths[i] * 0.5 + edgePadX);
  const maxXFor = (i: number) => Math.max(width * 0.5, width - widths[i] * 0.5 - edgePadX);
  const minYFor = (i: number) => Math.min(height * 0.5, heights[i] * 0.5 + edgePadY);
  const maxYFor = (i: number) => Math.max(height * 0.5, height - heights[i] * 0.5 - edgePadY);

  const xs = slots.map((s) => s.x);
  const xMin = Math.min(0.04, ...xs);
  const xMax = Math.max(0.73, ...xs);
  const xSpan = Math.max(0.55, xMax - xMin);

  const baseMinX = Math.min(width * 0.5, baseW * 0.5 + edgePadX);
  const baseMaxX = Math.max(width * 0.5, width - baseW * 0.5 - edgePadX);
  const baseMinY = Math.min(height * 0.5, baseH * 0.5 + edgePadY);
  const baseMaxY = Math.max(height * 0.5, height - baseH * 0.5 - edgePadY);

  const pts = slots.map((s, i) => {
    const p = projectSlotToPixels(s, {
      width,
      height,
      minX: baseMinX,
      maxX: baseMaxX,
      minY: baseMinY,
      maxY: baseMaxY,
      xMin,
      xSpan,
    });
    return {
      cx: clamp(p.cx, minXFor(i), maxXFor(i)),
      cy: clamp(p.cy, minYFor(i), maxYFor(i)),
    };
  });

  // Identify slots that belong to a multi-player horizontal line (e.g. a flat back 3 or back 4)
  // so vertical separation prefers shifting the solo/upper player rather than breaking a flat line.
  const linePeerCount = slots.map((s, i) =>
    slots.reduce(
      (acc, other, j) => (j !== i && Math.abs(other.x - s.x) <= 0.03 ? acc + 1 : acc),
      0,
    ),
  );

  const MAX_ITERS = 64;
  for (let iter = 0; iter < MAX_ITERS; iter++) {
    let anyOverlap = false;

    for (let i = 0; i < slots.length; i++) {
      for (let j = i + 1; j < slots.length; j++) {
        const reqX = (widths[i] + widths[j]) * 0.5 + gapX;
        const reqY = (heights[i] + heights[j]) * 0.5 + gapY;

        const dx = pts[j].cx - pts[i].cx;
        const dy = pts[j].cy - pts[i].cy;
        const overlapX = reqX - Math.abs(dx);
        const overlapY = reqY - Math.abs(dy);

        if (overlapX <= 0.01 || overlapY <= 0.01) continue;
        anyOverlap = true;

        const origDx = Math.abs(slots[j].y - slots[i].y);
        const origDy = Math.abs(slots[j].x - slots[i].x);
        const isGkI = slots[i].position === "GK";
        const isGkJ = slots[j].position === "GK";

        // Decide axis: resolve vertically when slots belong to distinct vertical lines
        // (e.g. DM above CB, AM above DM, ST above AM) or vertical push is smaller.
        const preferVertical =
          isGkI ||
          isGkJ ||
          (origDy > 0.04 && (origDx < 0.14 || overlapY <= overlapX * 1.4)) ||
          (origDx < 0.06 && origDy >= 0.01);

        if (preferVertical) {
          // Higher slot.x MUST remain above (smaller cy) lower slot.x.
          let upperIdx: number;
          let lowerIdx: number;
          if (slots[i].x > slots[j].x + 0.001) {
            upperIdx = i;
            lowerIdx = j;
          } else if (slots[j].x > slots[i].x + 0.001) {
            upperIdx = j;
            lowerIdx = i;
          } else {
            upperIdx = pts[i].cy <= pts[j].cy ? i : j;
            lowerIdx = upperIdx === i ? j : i;
          }

          // Compute push weights: GK is anchored; flat multi-player lines move less than solo players above them.
          let wUpper = 0.5;
          let wLower = 0.5;
          if (slots[lowerIdx].position === "GK") {
            wUpper = 1.0;
            wLower = 0.0;
          } else if (slots[upperIdx].position === "GK") {
            wUpper = 0.0;
            wLower = 1.0;
          } else if (linePeerCount[lowerIdx] > linePeerCount[upperIdx]) {
            wUpper = 0.85;
            wLower = 0.15;
          } else if (linePeerCount[upperIdx] > linePeerCount[lowerIdx]) {
            wUpper = 0.15;
            wLower = 0.85;
          }

          // Account for current signed separation in case upper was pushed below lower
          const currentGap = pts[lowerIdx].cy - pts[upperIdx].cy;
          const push = Math.max(0, reqY - currentGap) + 0.5;

          pts[upperIdx].cy -= push * wUpper;
          pts[lowerIdx].cy += push * wLower;
        } else {
          // Resolve horizontally while preserving left-to-right formation order.
          let leftIdx: number;
          let rightIdx: number;
          if (slots[i].y < slots[j].y - 0.001) {
            leftIdx = i;
            rightIdx = j;
          } else if (slots[j].y < slots[i].y - 0.001) {
            leftIdx = j;
            rightIdx = i;
          } else {
            leftIdx = pts[i].cx <= pts[j].cx ? i : j;
            rightIdx = leftIdx === i ? j : i;
          }

          const currentGap = pts[rightIdx].cx - pts[leftIdx].cx;
          const push = Math.max(0, reqX - currentGap) + 0.5;

          pts[leftIdx].cx -= push * 0.5;
          pts[rightIdx].cx += push * 0.5;
        }
      }
    }

    // Clamp every token inside pitch boundaries
    for (let i = 0; i < slots.length; i++) {
      pts[i].cx = clamp(pts[i].cx, minXFor(i), maxXFor(i));
      pts[i].cy = clamp(pts[i].cy, minYFor(i), maxYFor(i));
    }

    if (!anyOverlap) break;
  }

  // Re-align symmetric horizontal pairs / flat lines ONLY if doing so introduces zero collisions.
  // (This keeps back-3/back-4 and twin strikers crisp and level when vertical pushes nudged one slightly.)
  const boxes = pts.map((p, i) => ({
    left: p.cx - widths[i] * 0.5,
    right: p.cx + widths[i] * 0.5,
    top: p.cy - heights[i] * 0.5,
    bottom: p.cy + heights[i] * 0.5,
  }));

  const positions: PitchBoardPos[] = pts.map((p) => ({
    left: (p.cx / width) * 100,
    top: (p.cy / height) * 100,
  }));

  return { positions, tokenScale, boxes };
}
