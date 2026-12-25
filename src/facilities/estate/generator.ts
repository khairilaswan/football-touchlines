import { layers, type Mapped } from "./layers";

// Paints one square, seamless map per surface from a relief in metres. Slopes
// and occlusion come from that relief, so light and colour always agree.
// `u` runs to the right and `v` up. Both are 0 to 1 and wrap.
const { floor, min, max, abs, sin, cos, sqrt, hypot, PI } = Math;
const clamp = (x: number, a = 0, b = 1) => (x < a ? a : x > b ? b : x);
const mix = (a: number, b: number, t: number) => a + (b - a) * t;
function step(a: number, b: number, x: number) {
  const t = clamp((x - a) / (b - a));
  return t * t * (3 - 2 * t);
}
const wrap = (i: number, n: number) => ((i % n) + n) % n;

function hash(x: number, y: number, seed: number) {
  let h = Math.imul(x, 374761393) ^ Math.imul(y, 668265263) ^ Math.imul(seed, 2147483629);
  h = Math.imul(h ^ (h >>> 13), 1274126177);
  h = Math.imul(h ^ (h >>> 16), 2246822519);
  return ((h ^ (h >>> 13)) >>> 0) / 4294967296;
}
function lattice(cols: number, rows: number, seed: number) {
  return Float32Array.from({ length: cols * rows }, (_, i) => hash(i % cols, floor(i / cols), seed));
}

class Map {
  readonly height: Float32Array;
  readonly rough: Float32Array;
  readonly rgb: Float32Array;
  constructor(
    readonly size: number,
    readonly metres: number,
  ) {
    this.height = new Float32Array(size * size);
    this.rough = new Float32Array(size * size);
    this.rgb = new Float32Array(size * size * 3);
  }
  put(i: number, height: number, r: number, g: number, b: number, rough: number) {
    this.height[i] = height;
    this.rough[i] = rough;
    this.rgb[i * 3] = r;
    this.rgb[i * 3 + 1] = g;
    this.rgb[i * 3 + 2] = b;
  }
  fill(paint: (u: number, v: number, i: number) => void) {
    const n = this.size;
    for (let y = 0, i = 0; y < n; y++) for (let x = 0; x < n; x++, i++) paint((x + 0.5) / n, (y + 0.5) / n, i);
  }
  /** Smooth noise around 0, about -0.5 to 0.5, with a whole number of cells per map. Each octave halves the cell. */
  noise(cols: number, rows: number, octaves: number, seed: number, gain = 0.5) {
    const n = this.size,
      out = new Float32Array(n * n);
    let total = 0;
    for (let o = 0; o < octaves; o++) total += gain ** o;
    for (let o = 0; o < octaves; o++) {
      const c = cols << o,
        r = rows << o,
        grid = lattice(c, r, seed + o * 17),
        weight = gain ** o / total;
      const line = new Float32Array(c),
        left = new Uint16Array(n),
        right = new Uint16Array(n),
        blend = new Float32Array(n);
      for (let x = 0; x < n; x++) {
        const at = ((x + 0.5) * c) / n,
          t = at - floor(at);
        left[x] = floor(at);
        right[x] = (left[x] + 1) % c;
        blend[x] = t * t * t * (t * (t * 6 - 15) + 10);
      }
      for (let y = 0; y < n; y++) {
        const at = ((y + 0.5) * r) / n,
          row = floor(at),
          t = at - row,
          k = t * t * t * (t * (t * 6 - 15) + 10);
        const low = row * c,
          high = ((row + 1) % r) * c;
        for (let x = 0; x < c; x++) line[x] = (grid[low + x] + (grid[high + x] - grid[low + x]) * k - 0.5) * weight;
        for (let x = 0, i = y * n; x < n; x++, i++) {
          const a = line[left[x]];
          out[i] += a + (line[right[x]] - a) * blend[x];
        }
      }
    }
    return out;
  }
  /** Read a field further up the map, by a share of its side. */
  up(i: number, share: number) {
    return (i + floor(share * this.size) * this.size) % (this.size * this.size);
  }
  /** Scattered round marks: pits, stones and spots. Radii in metres. */
  dots(count: number, seed: number, small: number, large: number, mark: (i: number, t: number, id: number) => void) {
    const n = this.size,
      scale = n / this.metres;
    for (let k = 0; k < count; k++) {
      const x = hash(k, 1, seed) * n,
        y = hash(k, 2, seed) * n,
        id = hash(k, 3, seed);
      const r = max(0.75, (small + (large - small) * id ** 3) * scale);
      for (let j = Math.ceil(y - r); j <= y + r; j++)
        for (let i = Math.ceil(x - r); i <= x + r; i++) {
          const d = hypot(i - x, j - y) / r;
          if (d < 1) mark(wrap(j, n) * n + wrap(i, n), 1 - d * d, id);
        }
    }
  }
}

/** Packed stones or granules: distance to the nearest centre and to its border, in cells, and which one it is. */
function pebbles(cols: number, rows: number, seed: number) {
  const px = lattice(cols, rows, seed),
    py = lattice(cols, rows, seed + 1),
    ids = lattice(cols, rows, seed + 2);
  const found = { near: 0, border: 0, id: 0 };
  return (u: number, v: number) => {
    const x = u * cols,
      y = v * rows;
    const a = floor(x),
      b = floor(y);
    let first = 9,
      second = 9,
      id = 0;
    for (let j = b - 1; j <= b + 1; j++) {
      const row = (j < 0 ? j + rows : j >= rows ? j - rows : j) * cols;
      for (let i = a - 1; i <= a + 1; i++) {
        const k = row + (i < 0 ? i + cols : i >= cols ? i - cols : i);
        const dx = i + px[k] - x,
          dy = j + py[k] - y;
        const d = dx * dx + dy * dy;
        if (d < first) {
          second = first;
          first = d;
          id = k;
        } else if (d < second) second = d;
      }
    }
    found.near = sqrt(first);
    found.border = sqrt(second) - found.near;
    found.id = ids[id];
    return found;
  };
}

const painters: Record<Mapped, (m: Map) => void> = {
  // Rolled or sprayed coat: faint orange peel, dust and rubbed patches.
  paint(m) {
    const peel = m.noise(90, 90, 2, 11),
      worn = m.noise(5, 5, 5, 12);
    m.fill((_u, _v, i) => {
      const w = worn[i],
        c = 0.6 * (1 + w * 0.16);
      m.put(i, peel[i] * 0.00022, c, c, c * (1 - w * 0.05), 0.46 + w * 0.34);
    });
  },
  // Stretcher bond: 215 x 65 mm bricks, 10 mm joints struck nearly flush. The shader gives each brick its own tone.
  brick(m) {
    const edge = m.noise(56, 56, 3, 21, 0.6),
      grit = m.noise(180, 180, 2, 22, 0.8),
      face = m.noise(18, 30, 4, 23, 0.6),
      stain = m.noise(4, 4, 5, 24);
    m.fill((u, v, i) => {
      const y = v * 24,
        row = floor(y);
      const x = u * 8 + (row & 1 ? 0.5 : 0),
        col = floor(x) % 8;
      const fx = x - floor(x),
        fy = y - row;
      const g = grit[i],
        f = face[i];
      const dx = max(0, 0.0085 - min(fx, 1 - fx) * 0.225),
        dy = max(0, 0.0085 - min(fy, 1 - fy) * 0.075);
      // Distance outside the outline of a brick with chipped edges.
      const joint = step(-0.0012, 0.0016, hypot(dx, dy) - 0.0036 + edge[i] * 0.0052);
      const tone = hash(col, row, 25),
        fire = hash(col, row, 26),
        lean = hash(col, row, 27) - 0.5,
        burnt = fire > 0.88 ? 1 : 0;
      // Coal in the clay leaves dark specks.
      const c = (0.84 + tone * 0.3 + f * 0.85 + g * 0.6 - max(0, g - 0.2) * 1.6) * (burnt ? 0.66 : fire < 0.07 ? 1.2 : 1);
      const lime = max(0, stain[i] - 0.13) * 0.9,
        sand = 0.36 * (0.9 + g * 0.9 + stain[i] * 0.9);
      const height = mix(0.0008 * lean + (fx - 0.5) * lean * 0.003 + g * 0.0012 + f * 0.002, -0.0026 + fy * 0.0004 + g * 0.0016, joint);
      m.put(
        i,
        height,
        mix(mix(0.34 * c, 0.44, lime), sand, joint),
        mix(mix((0.156 + (tone - 0.5) * 0.026 + burnt * 0.03) * c, 0.4, lime), sand * 0.94, joint),
        mix(mix((0.1 + burnt * 0.04) * c, 0.36, lime), sand * 0.83, joint),
        mix(0.86 - f * 0.2, 0.96, joint),
      );
    });
  },
  // Sponge-floated render: fine sand, float swirls and soft damp marks.
  render(m) {
    const sand = pebbles(400, 400, 31),
      swirl = m.noise(9, 9, 5, 32, 0.55),
      fine = m.noise(150, 150, 2, 33, 0.8),
      damp = m.noise(2, 2, 6, 34);
    m.fill((u, v, i) => {
      const s = swirl[i],
        f = fine[i],
        d = damp[i],
        grain = max(0, 0.62 - sand(u, v).near);
      const c = 1 + s * 0.16 + f * 0.17 + d * 0.18 + grain * 0.1;
      m.put(i, s * 0.0036 + f * 0.0012 + grain * 0.0011, 0.58 * c, 0.56 * c, 0.52 * c * (1 - d * 0.05), 0.92 - s * 0.1);
    });
  },
  // Cast against 150 mm boards, with grain, leaks at the joints and air holes.
  concrete(m) {
    const cloud = m.noise(3, 3, 6, 41, 0.6),
      wood = m.noise(110, 5, 3, 42),
      fine = m.noise(220, 220, 2, 43, 0.7);
    m.fill((u, _v, i) => {
      const x = u * 16,
        board = floor(x),
        f = x - board,
        lift = hash(board, 1, 44) - 0.5;
      const g = wood[m.up(i, hash(board, 2, 44))],
        n = fine[i],
        q = cloud[i];
      const seam = 1 - step(0, 0.022, min(f, 1 - f));
      const c = 1 + q * 0.42 + g * 0.13 + n * 0.16 + lift * 0.09 - seam * 0.12;
      m.put(
        i,
        lift * 0.0012 + g * 0.0011 + n * 0.0006 + q * 0.002 + seam * 0.0011,
        0.4 * c,
        0.39 * c,
        0.37 * c * (1 - q * 0.1),
        0.86 - q * 0.22,
      );
    });
    m.dots(700, 45, 0.0012, 0.006, (i, t) => {
      m.height[i] -= 0.0042 * t;
      for (let k = 0; k < 3; k++) m.rgb[i * 3 + k] *= 1 - 0.42 * t;
    });
  },
  // 600 x 400 mm flags in half bond, with sanded joints and trodden gum.
  paving(m) {
    const grit = m.noise(256, 256, 2, 51, 0.8),
      stone = pebbles(300, 300, 52),
      wear = m.noise(4, 4, 6, 53, 0.55),
      ragged = m.noise(90, 90, 2, 54);
    m.fill((u, v, i) => {
      const y = v * 6,
        row = floor(y);
      const x = u * 4 + (row & 1 ? 0.5 : 0),
        col = floor(x) % 4;
      const fx = x - floor(x),
        fy = y - row;
      const d = min(min(fx, 1 - fx) * 0.6, min(fy, 1 - fy) * 0.4) + ragged[i] * 0.0028;
      const joint = 1 - step(0.0026, 0.0052, d),
        arris = 1 - step(0.004, 0.013, d);
      const tone = hash(col, row, 55) - 0.5,
        warm = hash(col, row, 56) - 0.5,
        tilt = hash(col, row, 57) - 0.5;
      const g = grit[i],
        w = wear[i],
        s = stone(u, v);
      const fleck = s.near < 0.42 ? (s.id - 0.45) * 0.34 : 0;
      const c = (1 + tone * 0.16 + w * 0.34 + g * 0.26 + fleck) * (1 - arris * 0.1);
      const height = (fx - 0.5) * tilt * 0.004 + tilt * 0.0012 + g * 0.001 + fleck * 0.0006 - arris * arris * 0.0016;
      const dirt = 0.15 * (1 + g * 0.9);
      m.put(
        i,
        mix(height, -0.0052 + g * 0.0018, joint),
        mix(0.4 * c * (1 + warm * 0.05), dirt, joint),
        mix(0.385 * c, dirt * 0.93, joint),
        mix(0.355 * c * (1 - warm * 0.07), dirt * 0.78, joint),
        mix(0.85 - w * 0.3, 0.97, joint),
      );
    });
    m.dots(17, 58, 0.007, 0.018, (i, t, id) => {
      const k = step(0, 0.35, t) * (0.2 + id * 0.24);
      for (let j = 0; j < 3; j++) m.rgb[i * 3 + j] *= 1 - k;
      m.height[i] += 0.0006 * k;
    });
  },
  // Broken stone in bitumen, rolled flat. Every stone has a grey of its own. Tar has bled up in places and fills the gaps.
  asphalt(m) {
    const large = pebbles(165, 165, 61),
      small = pebbles(390, 390, 62),
      grit = m.noise(240, 240, 2, 63, 0.8),
      bleed = m.noise(3, 3, 6, 64, 0.6);
    m.fill((u, v, i) => {
      const a = large(u, v),
        id = a.id,
        stone = id > 0.4 ? step(0.04, 0.2, a.border) * (1 - step(0.4, 0.62, a.near)) : 0;
      const b = small(u, v),
        chip = b.id > 0.35 ? step(0.05, 0.3, b.border) : 0;
      const g = grit[i],
        t = step(0.04, 0.22, bleed[i]);
      const luck = (id * 97) % 1,
        tint = (((id * 31) % 1) - 0.45) * stone * 0.16;
      const grey = 0.075 + luck ** 1.7 * 0.15 + (luck > 0.95 ? 0.07 : 0) + g * 0.05,
        base = 0.062 * (1 + g * 0.8) + chip * 0.085 * ((b.id * 53) % 1);
      const c = mix(base, grey, stone * (1 - t * 0.5)) * (1 - t * 0.1);
      m.put(
        i,
        (stone * 0.0015 + chip * 0.0006 + g * 0.0005) * (1 - t * 0.5),
        c * (1 + tint),
        c,
        c * (1 - tint),
        0.94 - t * 0.16 - stone * 0.1,
      );
    });
  },
  // Interlocking tiles, 300 mm wide on a 300 mm gauge. `v` runs up the slope.
  rooftile(m) {
    const grit = m.noise(220, 220, 2, 71, 0.8),
      moss = m.noise(9, 9, 5, 72, 0.6),
      ragged = m.noise(50, 50, 2, 73);
    m.fill((u, v, i) => {
      const y = v * 8 + ragged[i] * 0.016,
        row = wrap(floor(y), 8),
        fy = y - floor(y);
      const x = u * 8,
        col = floor(x),
        fx = x - col;
      const tone = hash(col, row, 74) - 0.5,
        warm = hash(col, row, 75) - 0.5;
      // Two rolls per tile and a side lock where the next tile hooks on.
      const roll = 0.5 + 0.5 * cos((fx - 0.25) * 4 * PI),
        lock = 1 - step(0.008, 0.028, min(fx, 1 - fx));
      const lip = 1 - step(0, 0.05, fy),
        under = step(0.86, 1, fy);
      const g = grit[i],
        lichen = step(0.12, 0.26, moss[i]) * (0.45 + g);
      const c = (1 + tone * 0.26 + g * 0.34 + lip * 0.08) * (1 - lock * 0.35) * (1 - under * 0.35);
      const height = 0.019 * (1 - fy) - lip * lip * 0.003 + roll * roll * 0.02 - lock * 0.005 + g * 0.0008 + tone * 0.003;
      m.put(
        i,
        height,
        mix(0.25 * c * (1 + warm * 0.1), 0.3, lichen * 0.5),
        mix(0.212 * c, 0.3, lichen * 0.5),
        mix(0.195 * c * (1 - warm * 0.1), 0.24, lichen * 0.5),
        0.82 + g * 0.1 + lichen * 0.12,
      );
    });
  },
  // Coated steel sheet: 250 mm trapezoid ribs, a lap each metre and its screws.
  cladding(m) {
    const film = m.noise(40, 3, 4, 81),
      cloud = m.noise(4, 4, 5, 82);
    m.fill((u, v, i) => {
      const x = u * 8,
        f = x - floor(x),
        fy = v * 2 - floor(v * 2);
      const rib = step(0.18, 0.3, f) * (1 - step(0.5, 0.62, f)),
        flute = max(0, 1 - abs(((f + 0.4) % 1) - 0.27) / 0.03) * 0.0022;
      const w = film[i],
        q = cloud[i];
      const c = 0.6 * (1 + w * 0.07 + q * 0.09) * (0.7 + step(0, 0.004, fy) * 0.3);
      m.put(i, rib * 0.026 + flute + (1 - fy) * 0.0012, c, c, c, 0.42 + q * 0.2 + w * 0.12);
    });
    const n = m.size,
      r = max(1.2, (0.009 / m.metres) * n);
    for (let screw = 0; screw < 16; screw++) {
      const x = (((screw % 8) + 0.02) / 8) * n,
        y = ((floor(screw / 8) + 0.035) / 2) * n;
      for (let j = Math.ceil(y - r); j <= y + r; j++)
        for (let i = Math.ceil(x - r); i <= x + r; i++) {
          if (hypot(i - x, j - y) > r) continue;
          const k = wrap(j, n) * n + wrap(i, n);
          m.height[k] += 0.004;
          for (let c = 0; c < 3; c++) m.rgb[k * 3 + c] *= 0.62;
        }
    }
  },
  // Brushed along `v`. Mostly a change in gloss, hardly any relief.
  steel(m) {
    const line = m.noise(340, 5, 2, 91, 0.8),
      band = m.noise(28, 2, 4, 92),
      smear = m.noise(5, 5, 5, 93);
    m.fill((_u, _v, i) => {
      const l = line[i],
        b = band[i],
        s = smear[i];
      const c = 0.56 * (1 + l * 0.24 + b * 0.16 + s * 0.12);
      m.put(i, l * 0.00014, c, c, c, 0.4 + l * 0.22 + b * 0.16 + s * 0.3);
    });
  },
  // Planed 150 mm boards with rings, pores and open joints. Grain follows `v`.
  timber(m) {
    const ring = m.noise(20, 1, 4, 101, 0.4),
      pore = m.noise(330, 9, 2, 102, 0.8),
      fibre = m.noise(150, 3, 3, 103),
      tan = m.noise(3, 2, 4, 104);
    m.fill((u, _v, i) => {
      const x = u * 8,
        board = floor(x),
        f = x - board;
      const a = hash(board, 1, 105),
        tone = hash(board, 2, 105) - 0.5,
        k = m.up(i, a);
      // Contour lines of a stretched field look like flat-sawn growth rings.
      const field = ring[k] * 8 + (f - 0.5) * (a - 0.3) * 9 + 40,
        t = field - floor(field);
      const late = step(0.2, 0.86, t) * (1 - step(0.86, 1, t));
      const p = pore[k],
        s = fibre[k];
      const joint = 1 - step(0.008, 0.026, min(f, 1 - f));
      const c = (1 + tone * 0.3 - late * 0.17 + p * 0.42 + s * 0.42 + tan[i] * 0.22) * (1 - joint * 0.78);
      m.put(
        i,
        p * 0.0005 - late * 0.0002 + tone * 0.0012 - joint * 0.004,
        0.385 * c,
        0.235 * c * (1 + tone * 0.08),
        0.128 * c * (1 - late * 0.1 + tone * 0.1),
        0.62 + late * 0.06 - p * 0.2 + joint * 0.2,
      );
    });
  },
  // Blades drawn one over the other, longest and lightest on top. They grow in clumps, and those of a clump lean the same way.
  lawn(m) {
    const n = m.size,
      scale = n / m.metres;
    const patch = m.noise(4, 4, 5, 111),
      dry = m.noise(7, 7, 4, 112),
      clump = m.noise(27, 27, 2, 114),
      lay = m.noise(11, 11, 2, 115);
    m.fill((_u, _v, i) => m.put(i, 0, 0.05 + patch[i] * 0.03, 0.062 + patch[i] * 0.03, 0.024, 0.98));
    const count = 26000 * m.metres * m.metres;
    for (let k = 0; k < count; k++) {
      const layer = k / count;
      let x = hash(k, 1, 113) * n,
        y = hash(k, 2, 113) * n;
      const root = floor(y) * n + floor(x);
      const id = hash(k, 3, 113),
        hue = hash(k, 4, 113),
        curl = (hash(k, 5, 113) - 0.5) * 1.6;
      const tuft = clump[root];
      let angle = (lay[root] * 3 + hash(k, 6, 113) * 0.55) * 2 * PI;
      const steps = max(3, Math.round((0.022 + id * 0.036) * (1 + patch[root] * 0.8) * scale));
      const straw = hue > 0.965 - max(0, dry[root]) * 0.4 ? 1 : 0;
      const light = (0.72 + id * 0.36) * (0.62 + layer * 0.5) * (1 + patch[root] * 0.4 + tuft * 1.1);
      const r = mix(0.085 + hue * 0.05, 0.24, straw) * light,
        g = mix(0.17 + hue * 0.025, 0.225, straw) * light,
        b = mix(0.04 + hue * 0.012, 0.1, straw) * light;
      // A blade is about 3 mm wide, never under one texel.
      const wide = max(1, Math.round(0.003 * scale)),
        flat = abs(cos(angle)) > 0.7;
      for (let s = 0; s < steps; s++) {
        const t = s / steps,
          height = layer * 0.009 + tuft * 0.02 + sin(t * PI * 0.8) * 0.007,
          shade = 0.74 + t * 0.4;
        for (let w = 0; w < wide; w++) {
          const i = wrap(floor(y) + (flat ? w : 0), n) * n + wrap(floor(x) + (flat ? 0 : w), n);
          if (height > m.height[i] - 0.004) m.put(i, height, r * shade, g * shade, b * shade, 0.96 - t * 0.1);
        }
        x += cos(angle);
        y += sin(angle);
        angle += curl / steps;
      }
    }
  },
  // Clods, crumbs and small stones.
  soil(m) {
    const clod = m.noise(12, 12, 6, 121, 0.62),
      crumb = pebbles(170, 170, 122),
      wet = m.noise(3, 3, 5, 124);
    m.fill((u, v, i) => {
      const h = clod[i],
        q = crumb(u, v),
        lump = max(0, 0.6 - q.near) * q.id;
      const c = 1 + h * 1.5 + lump * 0.4 - wet[i] * 0.6;
      m.put(i, h * 0.034 + lump * 0.005, 0.17 * c, 0.115 * c, 0.07 * c, 0.97);
    });
    m.dots(700, 123, 0.002, 0.016, (i, t, id) => {
      if (t < 0.2) return;
      const c = 0.15 + ((id * 13) % 1) * 0.14;
      m.put(i, m.height[i] + sqrt(t) * 0.004, c, c * 0.92, c * 0.8, 0.85);
    });
  },
  // Long interlaced ridges between dark furrows.
  bark(m) {
    const ridge = m.noise(13, 3, 1, 131),
      split = m.noise(21, 5, 3, 132, 0.55),
      flake = m.noise(26, 22, 4, 133, 0.62),
      fine = m.noise(150, 60, 2, 134, 0.8),
      algae = m.noise(3, 3, 5, 135);
    m.fill((_u, _v, i) => {
      const f = flake[i],
        n = fine[i];
      const r = 1 - abs(ridge[i] * 2 + split[i] * 0.55) * 1.7,
        s = 1 - abs(split[i] + f * 0.16) * 3.4;
      const furrow = step(0.62, 0.98, r) + step(0.7, 1, s) * 0.55,
        top = 1 - min(1, furrow),
        a = step(0.02, 0.22, algae[i]) * top;
      const c = (0.42 + top * 0.6 + f * 0.7 + n * 0.45) * (1 - (1 - top) * 0.25);
      m.put(i, top * 0.012 + f * 0.008 + n * 0.0018, 0.18 * c * (1 - a * 0.1), 0.14 * c * (1 + a * 0.05), 0.104 * c * (1 - a * 0.08), 0.95);
    });
  },
  // Bound granules with a few light flecks.
  rubber(m) {
    const grain = pebbles(230, 230, 141),
      cloud = m.noise(4, 4, 5, 142);
    m.fill((u, v, i) => {
      const g = grain(u, v),
        fleck = g.id > 0.95 ? 1 : 0;
      const c = mix(0.1 + g.id * 0.04, 0.3, fleck) * (1 + cloud[i] * 0.3) * (0.7 + step(0, 0.3, g.border) * 0.3);
      m.put(i, step(0, 0.45, g.border) * 0.0008 + g.id * 0.0003, c, c, c * 1.03, 0.92 - fleck * 0.1);
    });
  },
  // Glazed 300 mm tiles with 4 mm cement joints.
  tile(m) {
    const glaze = m.noise(12, 12, 3, 151),
      dust = m.noise(5, 5, 5, 152),
      sand = m.noise(230, 230, 2, 153, 0.8);
    m.fill((u, v, i) => {
      const x = u * 4,
        y = v * 4,
        col = floor(x),
        row = floor(y);
      const d = min(min(x - col, 1 - x + col), min(y - row, 1 - y + row)) * 0.3;
      const joint = 1 - step(0.0014, 0.0028, d),
        edge = 1 - step(0.0024, 0.0065, d);
      const tilt = hash(col, row, 155) - 0.5,
        q = dust[i],
        s = sand[i];
      const c = 0.56 * (1 + (hash(col, row, 154) - 0.5) * 0.07 + q * 0.09),
        grout = 0.27 * (1 + s * 0.4 + q * 0.4);
      m.put(
        i,
        mix(glaze[i] * 0.0004 + (x - col - 0.5) * tilt * 0.0009 - edge * edge * 0.0009, -0.0021 + s * 0.0004, joint),
        mix(c, grout, joint),
        mix(c, grout * 0.98, joint),
        mix(c * 0.985, grout * 0.93, joint),
        mix(0.2 + q * 0.24, 0.92, joint),
      );
    });
  },
  // Plain weave, 2.5 mm threads, with uneven yarn.
  fabric(m) {
    const slub = m.noise(70, 70, 2, 161),
      fold = m.noise(4, 4, 4, 162),
      hair = m.noise(250, 250, 2, 163, 0.8);
    m.fill((u, v, i) => {
      const x = u * 160,
        y = v * 160,
        over = (floor(x) + floor(y)) & 1;
      const across = abs(sin(x * PI)),
        along = abs(sin(y * PI));
      // A thread rises over its neighbour and dips under the next one.
      const h = max(across * (over ? 1 : 0.45 + along * 0.2), along * (over ? 0.45 + across * 0.2 : 1));
      const c = 0.42 * (0.5 + h * 0.62 + slub[i] * 0.3 + fold[i] * 0.14 + hair[i] * 0.3);
      m.put(i, h * 0.0007 + hair[i] * 0.0003, c, c, c, 0.95 - h * 0.05);
    });
  },
};

// Mean height within a square window, by running sums. Wraps at the edges.
function blur(source: Float32Array, n: number, r: number) {
  // Each pass smooths the rows and turns the map over its diagonal.
  const pass = (from: Float32Array) => {
    const to = new Float32Array(from.length),
      width = 2 * r + 1;
    for (let y = 0; y < n; y++) {
      const start = y * n;
      let sum = 0;
      for (let k = -r; k <= r; k++) sum += from[start + wrap(k, n)];
      for (let x = 0; x < n; x++) {
        const enter = x + r + 1,
          leave = x - r;
        to[x * n + y] = sum / width;
        sum += from[start + (enter < n ? enter : enter - n)] - from[start + (leave < 0 ? leave + n : leave)];
      }
    }
    return to;
  };
  return pass(pass(source));
}

const encode = Uint8Array.from({ length: 4097 }, (_, i) => {
  const c = i / 4096;
  return Math.round(255 * (c <= 0.0031308 ? c * 12.92 : 1.055 * c ** (1 / 2.4) - 0.055));
});

/** `colour`: sRGB albedo and roughness. `relief`: slope x, slope y, occlusion and height. Row 0 is the lower edge. */
export function paintLayer(surface: Mapped, size: number) {
  const { metres, albedo } = layers[surface];
  const map = new Map(size, metres),
    { height, rgb, rough } = map;
  painters[surface](map);
  const colour = new Uint8Array(size * size * 4),
    relief = new Uint8Array(size * size * 4);

  // Bring the mean to the value in the table. Clipping moves it a little, so go round again.
  for (let c = 0; c < 3; c++)
    for (let gain = 0; abs(gain - 1) > 0.002;) {
      let sum = 0;
      for (let i = c; i < rgb.length; i += 3) sum += rgb[i];
      gain = (albedo[c] * size * size) / sum;
      for (let i = c; i < rgb.length; i += 3) rgb[i] = min(1, rgb[i] * gain);
    }
  let low = Infinity,
    high = -Infinity;
  for (let i = 0; i < height.length; i++) {
    low = min(low, height[i]);
    high = max(high, height[i]);
  }
  const texel = metres / size,
    near = blur(height, size, max(1, Math.round(0.006 / texel))),
    wide = blur(height, size, max(2, Math.round(0.03 / texel)));
  for (let y = 0, i = 0; y < size; y++) {
    const up = (y + 1 === size ? 0 : y + 1) * size,
      down = (y ? y - 1 : size - 1) * size;
    for (let x = 0; x < size; x++, i++) {
      const k = i * 4,
        h = height[i];
      const sx = (height[x ? i - 1 : i + size - 1] - height[x + 1 === size ? i + 1 - size : i + 1]) / (2 * texel),
        sy = (height[down + x] - height[up + x]) / (2 * texel),
        unit = 127.5 / sqrt(sx * sx + sy * sy + 1);
      const hollow = max(0, near[i] - h) * 65 + max(0, wide[i] - h) * 22;
      relief[k] = 128 + sx * unit;
      relief[k + 1] = 128 + sy * unit;
      relief[k + 2] = 255 * max(0.25, 1 / (1 + hollow));
      relief[k + 3] = (255 * (h - low)) / (high - low);
      colour[k] = encode[floor(rgb[i * 3] * 4096 + 0.5)];
      colour[k + 1] = encode[floor(rgb[i * 3 + 1] * 4096 + 0.5)];
      colour[k + 2] = encode[floor(rgb[i * 3 + 2] * 4096 + 0.5)];
      colour[k + 3] = 255 * clamp(rough[i], 0.04, 1);
    }
  }
  return { colour, relief };
}
