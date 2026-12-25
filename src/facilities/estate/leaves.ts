// Paints the leaf cards of trees and hedges: eight clusters of leaves on one
// sheet, with the tilt of every single leaf. Pure code, so a worker can run it.
// Row 0 is the lower edge, as in generator.ts.

const { floor, ceil, min, max, abs, sin, cos, sqrt, hypot, PI } = Math;
export const clamp = (x: number, a = 0, b = 1) => (x < a ? a : x > b ? b : x);
export const mix = (a: number, b: number, t: number) => a + (b - a) * t;
/** A linear colour from 0 to 4096 as an sRGB byte. */
export const encode = Uint8Array.from({ length: 4097 }, (_, i) => {
  const c = i / 4096;
  return Math.round(255 * (c <= 0.0031308 ? c * 12.92 : 1.055 * c ** (1 / 2.4) - 0.055));
});

/** Places on the sheet, four in a row from the lower left. */
export const clusters = ["lime", "maple", "oak", "beech", "birch", "poplar", "pine", "hedge"] as const;
export type Cluster = (typeof clusters)[number];
export const sheet = { columns: 4, rows: 2 };
/** Mean of every cluster, so that the tint of a tree is its real colour. The shader divides by it. */
export const middle = 0.22;
/** A few texels here are always solid. Trunks point at them. Leaf cards keep `margin` away from the edge of their place. */
export const margin = 0.02;
export const solid: [number, number] = [0.004 / sheet.columns, 0.004 / sheet.rows];

interface Leaf {
  /** Leaves in one cluster, and the length of one as a share of the cluster. */
  count: number;
  length: number;
  /** Half the width at a share of the length, both as a share of the length. */
  outline: (u: number) => number;
  /** Twigs that spread from the middle, and how far their leaves stand off them, in radians. */
  twigs: number;
  spread: number;
  /** Leaves of a drooping twig hang down. */
  hang: number;
}
const point = (u: number, widest: number, sharp: number) =>
  u < widest ? sqrt(sin(((u / widest) * PI) / 2)) : cos((((u - widest) / (1 - widest)) * PI) / 2) ** sharp;
const kinds: Record<Cluster, Leaf> = {
  lime: { count: 265, length: 0.092, outline: (u) => 0.44 * point(u, 0.3, 0.95), twigs: 6, spread: 0.95, hang: 0.35 },
  // Five points, drawn as one outline with deep notches.
  maple: {
    count: 200,
    length: 0.108,
    outline: (u) => 0.52 * point(u, 0.34, 0.9) * (0.76 + 0.24 * cos(u * 17)),
    twigs: 6,
    spread: 1,
    hang: 0.3,
  },
  oak: {
    count: 290,
    length: 0.094,
    outline: (u) => 0.31 * point(u, 0.62, 0.62) * (0.8 + 0.2 * cos(u * 27)),
    twigs: 7,
    spread: 0.9,
    hang: 0.05,
  },
  beech: { count: 310, length: 0.082, outline: (u) => 0.31 * point(u, 0.45, 0.9), twigs: 7, spread: 0.85, hang: 0.1 },
  birch: { count: 330, length: 0.06, outline: (u) => 0.4 * point(u, 0.26, 1.35), twigs: 6, spread: 0.8, hang: 0.75 },
  poplar: { count: 290, length: 0.078, outline: (u) => 0.47 * point(u, 0.24, 1.3), twigs: 7, spread: 0.8, hang: 0.1 },
  // Needles, in tufts along the twigs.
  pine: { count: 1700, length: 0.105, outline: (u) => 0.026 * min(1, (1 - u) * 6), twigs: 8, spread: 1.05, hang: 0 },
  hedge: { count: 560, length: 0.06, outline: (u) => 0.33 * point(u, 0.45, 0.8), twigs: 9, spread: 1, hang: 0 },
};

/** One cluster: colour and cover (r, g, b, a) and the slope of the leaves (x, y). */
interface Picture {
  colour: Float32Array;
  slope: Float32Array;
}

function stream(seed: number) {
  return () => {
    seed = (Math.imul(1664525, seed) + 1013904223) >>> 0;
    return ((seed ^ (seed >>> 15)) >>> 0) / 4294967296;
  };
}

function paintCluster(name: Cluster, n: number): Picture {
  const { count, length, outline, twigs, spread, hang } = kinds[name],
    needles = name === "pine",
    random = stream(clusters.indexOf(name) * 7919 + 17);
  const colour = new Float32Array(n * n * 4),
    slope = new Float32Array(n * n * 2);
  const put = (i: number, cover: number, r: number, g: number, b: number, x: number, y: number) => {
    const k = i * 4;
    colour[k] = mix(colour[k], r, cover);
    colour[k + 1] = mix(colour[k + 1], g, cover);
    colour[k + 2] = mix(colour[k + 2], b, cover);
    colour[k + 3] = max(colour[k + 3], cover);
    slope[i * 2] = mix(slope[i * 2], x, cover);
    slope[i * 2 + 1] = mix(slope[i * 2 + 1], y, cover);
  };
  // Twigs fan out from below the middle and carry side twigs in turn.
  type Twig = (t: number) => { x: number; y: number; a: number };
  const fan: Twig[] = [];
  function grow(x: number, y: number, angle: number, reach: number) {
    const bend = (random() - 0.5) * 0.9 - hang * cos(angle) * 0.7;
    const twig: Twig = (t) => {
      const a = angle + bend * t;
      return { x: x + cos(a) * reach * t, y: y + sin(a) * reach * t - hang * 0.05 * t * t, a };
    };
    fan.push(twig);
    return twig;
  }
  // Short ones fill the middle.
  for (let i = 0; i < 3; i++) grow(0.5, 0.48, i * 2.1 + random(), 0.2);
  for (let i = 0; i < twigs; i++) {
    const angle = PI / 2 + ((i + 0.5) / twigs - 0.5) * 2 * PI + (random() - 0.5) * 0.7,
      reach = (0.5 - length * 1.1) * (0.66 + random() * 0.34) * (1 - hang * 0.12 * max(0, -sin(angle)));
    const twig = grow(0.5 + (random() - 0.5) * 0.12, 0.48 + (random() - 0.5) * 0.12, angle, reach);
    for (const [k, t] of [0.24, 0.42, 0.6].entries()) {
      const at = twig(t + random() * 0.1);
      grow(at.x, at.y, at.a + (k % 2 ? 1 : -1) * (0.55 + random() * 0.5), reach * (0.8 - t) * (0.7 + random() * 0.4));
    }
  }
  for (const twig of fan) {
    const steps = ceil(n * 0.45);
    for (let s = 0; s < steps; s++) {
      const { x, y } = twig(s / steps),
        thick = max(0.6, n * 0.0026 * (1.3 - s / steps));
      for (let j = floor(y * n - thick); j <= y * n + thick; j++)
        for (let i = floor(x * n - thick); i <= x * n + thick; i++)
          if (i >= 0 && j >= 0 && i < n && j < n)
            put(j * n + i, clamp(thick + 0.5 - hypot(i + 0.5 - x * n, j + 0.5 - y * n)), 0.55, 0.42, 0.34, 0, 0);
    }
  }
  const leaves = Array.from({ length: count }, (_, i) => {
    const twig = fan[i % fan.length],
      t = 0.12 + 0.88 * random() ** 0.75,
      at = twig(t),
      side = random() < 0.5 ? 1 : -1;
    let angle = at.a + side * spread * (0.45 + random() * 0.75) * (t > 0.96 ? 0.3 : 1);
    // Gravity turns the leaf towards straight down.
    angle += Math.atan2(sin(-PI / 2 - angle), cos(-PI / 2 - angle)) * hang * (0.35 + random() * 0.3);
    return {
      ...at,
      angle,
      lift: random(),
      size: length * n * (0.72 + random() * 0.5),
      roll: (random() - 0.5) * 2.1,
      pitch: (random() - 0.5) * 1.3,
    };
  }).sort((a, b) => a.lift - b.lift);
  for (const { x, y, angle, lift, size, roll, pitch } of leaves) {
    const long = size * cos(pitch),
      wide = size * (needles ? 1 : max(0.3, cos(roll)));
    const ax = cos(angle),
      ay = sin(angle),
      half = wide * (needles ? 0.03 : 0.6),
      curl = (random() - 0.5) * 0.35;
    // Young leaves are yellower. Some show their dull lower side.
    const hue = random(),
      dull = !needles && random() < 0.16 ? 1 : 0,
      light = (0.5 + lift * 0.62) * (0.84 + random() * 0.32) * (1 + dull * 0.22);
    const red = light * (0.86 + hue * 0.3 + dull * 0.2),
      blue = light * (1.08 - hue * 0.42 + dull * 0.45);
    // First the shadow on the leaves behind, then the leaf.
    for (const shadow of needles ? [false] : [true, false]) {
      const cx = x * n + (shadow ? size * 0.05 : 0),
        cy = y * n - (shadow ? size * 0.09 : 0),
        soft = shadow ? size * 0.13 : 1;
      const from = (middle: number, along: number, across: number) =>
          max(0, floor(middle + min(0, along * long) - abs(across) * half - soft)),
        to = (middle: number, along: number, across: number) => min(n, middle + max(0, along * long) + abs(across) * half + soft);
      for (let j = from(cy, ay, ax); j < to(cy, ay, ax); j++)
        for (let i = from(cx, ax, ay); i < to(cx, ax, ay); i++) {
          const dx = i + 0.5 - cx,
            dy = j + 0.5 - cy,
            u = (dx * ax + dy * ay) / long;
          if (u <= 0 || u >= 1) continue;
          const v = (dy * ax - dx * ay) / wide - curl * u * (1 - u),
            edge = (outline(u) - abs(v)) * wide;
          const cover = clamp(edge / soft + 0.5);
          if (!cover) continue;
          const k = j * n + i;
          if (shadow) {
            const dark = 1 - 0.42 * cover * (1 - u * 0.4);
            for (let c = 0; c < 3; c++) colour[k * 4 + c] *= dark;
            continue;
          }
          // A pale middle rib, faint side ribs and a fold along the middle.
          const rib = needles ? 0 : 0.32 * clamp(1.4 - (abs(v) * wide) / max(0.7, n * 0.0014)),
            ribs = needles ? 0 : 0.1 * (abs(((u - abs(v) * 0.9) * 8) % 1) - 0.5);
          const l = 1 + rib + ribs,
            across = clamp(sin(roll) * 0.8 + (v > 0 ? 0.24 : -0.24), -0.9, 0.9),
            rise = clamp(sin(pitch) * 0.7 + (u - 0.5) * curl * 2, -0.7, 0.7);
          put(k, cover, red * l, light * l, blue * l * (1 - rib * 0.3), -ay * across + ax * rise, ax * across + ay * rise);
        }
    }
  }
  return { colour, slope };
}

/** The next smaller picture. Clear texels lend no colour to the leaves beside them. */
function halve({ colour, slope }: Picture, n: number): Picture {
  const m = n / 2,
    next = { colour: new Float32Array(m * m * 4), slope: new Float32Array(m * m * 2) };
  for (let y = 0, i = 0; y < m; y++)
    for (let x = 0; x < m; x++, i++) {
      let r = 0,
        g = 0,
        b = 0,
        cover = 0,
        sx = 0,
        sy = 0;
      for (let q = 0; q < 4; q++) {
        const k = (y * 2 + (q >> 1)) * n + x * 2 + (q & 1),
          a = colour[k * 4 + 3];
        r += colour[k * 4] * a;
        g += colour[k * 4 + 1] * a;
        b += colour[k * 4 + 2] * a;
        sx += slope[k * 2] * a;
        sy += slope[k * 2 + 1] * a;
        cover += a;
      }
      const w = max(cover, 1e-6);
      next.colour.set([r / w, g / w, b / w, cover / 4], i * 4);
      next.slope.set([sx / w, sy / w], i * 2);
    }
  return next;
}

export interface Sheet {
  width: number;
  height: number;
  /** Largest first. `colour` is sRGB with the cover in alpha, `slope` has two bytes per texel. */
  levels: { colour: Uint8Array; slope: Uint8Array }[];
}

/** All clusters at `n` texels each, with smaller pictures that cover as much as the largest: distant crowns stay full. */
export function paintLeaves(n: number): Sheet {
  const width = n * sheet.columns,
    height = n * sheet.rows;
  const levels = Array.from({ length: Math.log2(n) + 1 }, (_, k) => {
    const texels = (width >> k) * max(1, height >> k);
    return { colour: new Uint8Array(texels * 4), slope: new Uint8Array(texels * 2) };
  });
  clusters.forEach((name, place) => {
    let picture = paintCluster(name, n);
    const { colour } = picture,
      sum = [0, 0, 0, 0];
    let covered = 0;
    for (let i = 0; i < colour.length; i += 4) {
      const a = colour[i + 3];
      for (let c = 0; c < 3; c++) sum[c] += colour[i + c] * a;
      sum[3] += a;
      if (a > 0.5) covered++;
    }
    const mean = sum.slice(0, 3).map((s) => s / sum[3]);
    const share = covered / (n * n);
    for (let i = 0; i < colour.length; i += 4)
      for (let c = 0; c < 3; c++) colour[i + c] = colour[i + 3] ? min(1, (colour[i + c] * middle) / mean[c]) : middle;
    for (let k = 0, size = n; size >= 1; k++, size /= 2) {
      if (k) picture = halve(picture, size * 2);
      // Which cover would keep the same share of texels above one half?
      const bins = new Uint32Array(257);
      for (let i = 3; i < picture.colour.length; i += 4) bins[floor(picture.colour[i] * 256)]++;
      let edge = 256;
      for (let left = share * size * size; edge > 1 && left > 0; edge--) left -= bins[edge];
      const gain = k ? 128 / max(20, edge + 0.5) : 1;
      const row = width >> k,
        x0 = (place % sheet.columns) * size,
        y0 = floor(place / sheet.columns) * size;
      const { colour, slope } = levels[k];
      for (let y = 0, i = 0; y < size; y++)
        for (let x = 0; x < size; x++, i++) {
          const to = (y0 + y) * row + x0 + x,
            from = picture.colour;
          for (let c = 0; c < 3; c++) colour[to * 4 + c] = encode[floor((from[i * 4 + 3] ? from[i * 4 + c] : middle) * 4096)];
          colour[to * 4 + 3] = 255 * min(1, from[i * 4 + 3] * gain);
          slope[to * 2] = 127.5 + 127.5 * picture.slope[i * 2];
          slope[to * 2 + 1] = 127.5 + 127.5 * picture.slope[i * 2 + 1];
        }
    }
  });
  for (let y = 0; y < max(1, n / 64); y++)
    for (let x = 0; x < max(1, n / 64); x++)
      levels[0].colour.set(
        [encode[floor(middle * 4096)], encode[floor(middle * 4096)], encode[floor(middle * 4096)], 255],
        (y * width + x) * 4,
      );
  return { width, height, levels };
}
