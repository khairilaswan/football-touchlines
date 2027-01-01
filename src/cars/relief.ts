import * as T from "three";

// Small patterns that repeat: red and green hold the slope, blue the height.

const side = 256;
export type Relief = keyof typeof heights;

/** The same numbers every time. */
function dice(seed: number) {
  let s = seed >>> 0;
  return () => {
    s = (s + 0x6d2b79f5) | 0;
    let t = Math.imul(s ^ (s >>> 15), 1 | s);
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

/** Distances to the nearest and to the second of `n` by `n` loose points, in cells. Repeats at the edges. */
function cells(n: number, seed: number) {
  const roll = dice(seed),
    points = Array.from({ length: n * n }, () => [0.1 + 0.8 * roll(), 0.1 + 0.8 * roll(), roll()] as const);
  return (u: number, v: number) => {
    const x = u * n,
      y = v * n,
      [cx, cy] = [Math.floor(x), Math.floor(y)];
    let first = 9,
      second = 9,
      luck = 0;
    for (let j = cy - 1; j <= cy + 1; j++)
      for (let i = cx - 1; i <= cx + 1; i++) {
        const p = points[((j + n) % n) * n + ((i + n) % n)],
          d = Math.hypot(i + p[0] - x, j + p[1] - y);
        if (d < first) [second, first, luck] = [first, d, p[2]];
        else if (d < second) second = d;
      }
    return { first, second, luck };
  };
}

/** Soft noise with `n` bumps to a side. */
function noise(n: number, seed: number) {
  const roll = dice(seed),
    values = Float32Array.from({ length: n * n }, roll),
    at = (i: number, j: number) => values[((j + n) % n) * n + ((i + n) % n)],
    ease = (t: number) => t * t * (3 - 2 * t);
  return (u: number, v: number) => {
    const [x, y] = [u * n, v * n],
      [i, j] = [Math.floor(x), Math.floor(y)],
      [a, b] = [ease(x - i), ease(y - j)];
    return (at(i, j) * (1 - a) + at(i + 1, j) * a) * (1 - b) + (at(i, j + 1) * (1 - a) + at(i + 1, j + 1) * a) * b;
  };
}

/** The same, drawn out: `n` bumps one way and `m` the other. */
function strands(n: number, m: number, seed: number) {
  const roll = dice(seed),
    values = Float32Array.from({ length: n * m }, roll),
    at = (i: number, j: number) => values[((j + m) % m) * n + ((i + n) % n)],
    ease = (t: number) => t * t * (3 - 2 * t);
  return (u: number, v: number) => {
    const [x, y] = [u * n, v * m],
      [i, j] = [Math.floor(x), Math.floor(y)],
      [a, b] = [ease(x - i), ease(y - j)];
    return (at(i, j) * (1 - a) + at(i + 1, j) * a) * (1 - b) + (at(i, j + 1) * (1 - a) + at(i + 1, j + 1) * a) * b;
  };
}

const heights = {
  /** Plastic with the grain of leather. */
  leather() {
    const big = cells(26, 3),
      fine = noise(96, 5);
    return (u: number, v: number) => {
      const { first, second, luck } = big(u, v);
      return T.MathUtils.smoothstep(second - first, 0.02, 0.34) * (0.72 + 0.2 * luck) + 0.1 * fine(u, v);
    };
  },
  /** Flat woven cloth of a seat, with lighter yarn here and there. */
  cloth() {
    const yarn = noise(64, 8),
      fuzz = noise(128, 9),
      n = 16;
    return (u: number, v: number) => {
      const [x, y] = [u * n, v * n],
        over = (Math.floor(x) + Math.floor(y)) % 2 === 0,
        [a, b] = [x % 1, y % 1],
        [along, across] = over ? [a, b] : [b, a],
        round = Math.sqrt(Math.max(0, 1 - (2 * across - 1) ** 2)),
        bow = Math.sin(Math.PI * along);
      return round * (0.35 + 0.45 * bow) + 0.16 * yarn(u, v) + 0.1 * fuzz(u, v);
    };
  },
  /** Cloth with rows of small holes, in the middle of a seat. */
  knit() {
    const fuzz = noise(128, 12),
      yarn = noise(50, 14);
    return (u: number, v: number) => {
      const y = v * 12,
        x = u * 12 + (Math.floor(y) % 2) * 0.5,
        hole = Math.hypot((x % 1) - 0.5, ((y % 1) - 0.5) * 0.86),
        row = 0.5 + 0.5 * Math.sin(u * Math.PI * 2 * 48);
      return T.MathUtils.smoothstep(hole, 0.17, 0.3) * (0.62 + 0.16 * row) + 0.12 * fuzz(u, v) + 0.1 * yarn(u, v);
    };
  },
  carpet() {
    const tufts = cells(60, 21),
      patches = noise(14, 22);
    return (u: number, v: number) => {
      const { first, luck } = tufts(u, v);
      return (1 - Math.min(1, first)) * (0.55 + 0.4 * luck) + 0.14 * patches(u, v);
    };
  },
  /** Each flake in the paint lies a little differently. */
  flakes() {
    const flake = cells(110, 31);
    return (u: number, v: number) => flake(u, v).luck;
  },
  /** Trowelled concrete. */
  concrete() {
    const layers = [3, 7, 17, 41, 97].map((n, i) => noise(n, 40 + i));
    return (u: number, v: number) => layers.reduce((sum, f, i) => sum + f(u, v) * [0.3, 0.26, 0.2, 0.14, 0.1][i], 0);
  },
  /** Long grain of oak. */
  wood() {
    const wide = noise(4, 51),
      rings = noise(90, 52),
      pores = noise(200, 53);
    return (u: number, v: number) => 0.3 * wide(u, v) + 0.45 * rings(u, Math.round(v * 3) / 3) + 0.25 * pores(u, v * 0.06);
  },
  /** One sheet of wood whose grain runs along: year rings that wander, and short pores. */
  veneer() {
    const sway = strands(3, 4, 61),
      tone = strands(2, 9, 62),
      fibre = strands(5, 100, 63),
      pores = strands(16, 128, 64);
    return (u: number, v: number) => {
      const year = v * 11 + 2.6 * sway(u, v),
        late = (year % 1) ** 2.2;
      return 0.16 + 0.34 * late + 0.22 * tone(u, v) + 0.2 * fibre(u, v) + 0.1 * pores(u, v);
    };
  },
  /** Metal brushed one way. */
  brushed() {
    const long = strands(3, 128, 71),
      short = strands(9, 128, 72);
    return (u: number, v: number) => 0.55 * long(u, v) + 0.45 * short(u, v);
  },
};

const made = new Map<Relief, T.DataTexture>();
/** A pattern. Everybody gets the same one. */
export function relief(kind: Relief) {
  const old = made.get(kind);
  if (old) return old;
  const height = heights[kind](),
    map = Float32Array.from({ length: side * side }, (_, i) => height(((i % side) + 0.5) / side, (Math.floor(i / side) + 0.5) / side)),
    data = new Uint8Array(side * side * 4),
    at = (i: number, j: number) => map[((j + side) % side) * side + ((i + side) % side)],
    roll = dice(77),
    byte = (v: number) => Math.round(255 * Math.min(1, Math.max(0, v)));
  const leaning = new Map<number, [number, number]>();
  for (let j = 0; j < side; j++)
    for (let i = 0; i < side; i++) {
      const h = at(i, j);
      let slope = [(at(i + 1, j) - at(i - 1, j)) * 0.9, (at(i, j + 1) - at(i, j - 1)) * 0.9];
      if (kind === "flakes") {
        if (!leaning.has(h)) leaning.set(h, [roll() - 0.5, roll() - 0.5]);
        slope = leaning.get(h)!;
      }
      data.set([byte(0.5 + slope[0]), byte(0.5 + slope[1]), byte(h), 255], (j * side + i) * 4);
    }
  const texture = new T.DataTexture(data, side, side);
  texture.wrapS = texture.wrapT = T.RepeatWrapping;
  texture.magFilter = T.LinearFilter;
  texture.minFilter = T.LinearMipmapLinearFilter;
  texture.generateMipmaps = true;
  texture.anisotropy = 8;
  texture.needsUpdate = true;
  made.set(kind, texture);
  return texture;
}

/** The graphics card forgets them. They are made again when a car is looked at again. */
export function forgetReliefs() {
  for (const texture of made.values()) texture.dispose();
  made.clear();
}
