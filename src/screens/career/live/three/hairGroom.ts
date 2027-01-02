import * as T from "three";
import { randomStream } from "./surfaces";
import { rooted, type Edges } from "./hairline";
import type { Hairdo, Locks, Tie } from "./hairStyles";

// Hair with a shape: a quiff, a bob, braids, a bun. The scalp is planted with
// locks, and each lock is grown from its root: along the head where it is
// combed, up where it stands, and down the neck and behind the shoulders where
// it hangs. What comes out is a few thousand narrow ribbons that hairStrands.ts
// paints as strands. The short hair under them and at the sides is the fur of
// hairFur.ts.

type Attributes = Record<string, T.BufferAttribute>;
const { clamp, lerp, smoothstep } = T.MathUtils;
const V = (x = 0, y = 0, z = 0) => new T.Vector3(x, y, z);

/** The middle of the skull, and how far it reaches sideways, up and to the front. */
const MIDDLE = V(0, 0.695, 0.052),
  REACH = V(0.079, 0.101, 0.104);
const AROUND = 48,
  UP = 24;

/** The bones of the head, the neck and the chest: see athlete.json. */
const HEAD = 15,
  NECK = 17,
  CHEST = 16;

/** Where the head and shoulders of one body are, for hair that lies on them. */
export class Bust {
  private bare: Float32Array;
  private eared: Float32Array;
  /** Front and back of the trunk, in columns across and rows up. */
  private back = new Float32Array(41 * 30).fill(9);
  private front = new Float32Array(41 * 30).fill(-9);

  constructor({ position, part }: Attributes, arms: (vertex: number) => boolean) {
    const bare = new Float32Array(AROUND * UP),
      eared = new Float32Array(AROUND * UP),
      q = V();
    for (let i = 0; i < position.count; i++) {
      const kind = part.getX(i),
        [x, y, z] = [position.getX(i), position.getY(i), position.getZ(i)];
      if (kind === 0 && y > 0.58) {
        q.set(x, y, z).sub(MIDDLE).divide(REACH);
        const rho = q.length(),
          at = this.cell(q.divideScalar(rho));
        const ear = Math.abs(x) > 0.0725 && Math.hypot((z - 0.045) / 0.03, (y - 0.668) / 0.045) < 1;
        eared[at] = Math.max(eared[at], rho);
        if (!ear) bare[at] = Math.max(bare[at], rho);
      }
      if (kind > 1 || y > 0.61 || y < 0.18 || Math.abs(x) > 0.25 || arms(i)) continue;
      const column = Math.round((x + 0.24) / 0.012),
        row = Math.round((y - 0.18) / 0.015);
      for (let c = column - 1; c <= column + 1; c++)
        for (let r = row - 1; r <= row + 1; r++) {
          if (c < 0 || c > 40 || r < 0 || r > 29) continue;
          const at = r * 41 + c;
          this.back[at] = Math.min(this.back[at], z);
          this.front[at] = Math.max(this.front[at], z);
        }
    }
    this.bare = settle(bare);
    this.eared = settle(eared);
  }
  private cell(dir: T.Vector3) {
    const around = Math.round(((Math.atan2(dir.x, dir.z) / (2 * Math.PI) + 1) % 1) * AROUND) % AROUND,
      up = clamp(Math.round((Math.asin(clamp(dir.y, -1, 1)) / Math.PI + 0.5) * (UP - 1)), 0, UP - 1);
    return up * AROUND + around;
  }
  /** Metres from the skin of the head, and the way out. Over the ears, or behind them. */
  head(p: T.Vector3, out: T.Vector3, ears: boolean) {
    out.copy(p).sub(MIDDLE).divide(REACH);
    const rho = Math.max(1e-4, out.length());
    out.divideScalar(rho);
    const map = ears ? this.eared : this.bare,
      a = ((Math.atan2(out.x, out.z) / (2 * Math.PI) + 1) % 1) * AROUND,
      e = clamp((Math.asin(clamp(out.y, -1, 1)) / Math.PI + 0.5) * (UP - 1), 0, UP - 1.001);
    const [a0, e0] = [Math.floor(a), Math.floor(e)],
      [fa, fe] = [a - a0, e - e0],
      a1 = (a0 + 1) % AROUND,
      at = (row: number, column: number) => map[row * AROUND + (column % AROUND)];
    const skin = lerp(lerp(at(e0, a0), at(e0, a1), fa), lerp(at(e0 + 1, a0), at(e0 + 1, a1), fa), fe);
    const unit = Math.hypot(out.x * REACH.x, out.y * REACH.y, out.z * REACH.z);
    out.divide(REACH).normalize();
    return (rho - skin) * unit;
  }
  /** The chest and the back at this height, or nothing where there is only air. */
  trunk(x: number, y: number): [back: number, front: number] | undefined {
    const column = Math.round((x + 0.24) / 0.012),
      row = Math.round((y - 0.18) / 0.015);
    if (column < 0 || column > 40 || row < 0 || row > 29) return;
    const at = row * 41 + column;
    return this.front[at] < -1 ? undefined : [this.back[at], this.front[at]];
  }
}

/** Fills the holes between the vertices, then takes the corners off. */
function settle(map: Float32Array) {
  const round = (from: Float32Array, into: (own: number, sum: number, n: number) => number) =>
    from.map((own, at) => {
      const [row, column] = [Math.floor(at / AROUND), at % AROUND];
      let sum = 0,
        n = 0;
      for (const [r, c] of [[0, 1], [0, AROUND - 1], [1, 0], [-1, 0]]) {
        const near = row + r < 0 || row + r >= UP ? 0 : from[(row + r) * AROUND + ((column + c) % AROUND)];
        if (near) [sum, n] = [sum + near, n + 1];
      }
      return into(own, sum, n);
    });
  for (let k = 0; k < 24 && map.some((v) => !v); k++) map = round(map, (own, sum, n) => own || (n ? sum / n : 0));
  for (let k = 0; k < 2; k++) map = round(map, (own, sum, n) => Math.max(own * 0.995, (own + sum / n) / 2));
  return map;
}

/** One place where hair grows. */
interface Root {
  p: T.Vector3;
  n: T.Vector3;
  /** 0 at the ears, 1 on top. */
  top: number;
  /** 0 behind the ears, 1 at the forehead. */
  front: number;
  /** How far inside the hairline, from 0 to 1. */
  deep: number;
  /** -1 on the right, 1 on the left. */
  x: number;
}

const halton = (i: number, base: number) => {
  let f = 1,
    r = 0;
  for (; i > 0; i = Math.floor(i / base)) r += (f /= base) * (i % base);
  return r;
};

/** Spreads roots evenly over the scalp. The first ones of the list already cover all of it. */
export function plant(attributes: Attributes, index: ArrayLike<number>, count: number, edges: Edges) {
  const { position, normal, part } = attributes,
    faces: number[] = [],
    sums: number[] = [];
  let area = 0;
  const [a, b, c] = [V(), V(), V()];
  for (let t = 0; t < index.length; t += 3) {
    const corners = [index[t], index[t + 1], index[t + 2]];
    if (!corners.every((i) => part.getX(i) === 0 && position.getY(i) > 0.6)) continue;
    [a, b, c].forEach((v, k) => v.fromBufferAttribute(position, corners[k]));
    if (![a, b, c].some((v) => rooted(v, edges) > 0.02)) continue;
    area += b.clone().sub(a).cross(c.clone().sub(a)).length() / 2;
    faces.push(...corners);
    sums.push(area);
  }
  const roots: Root[] = [];
  for (let i = 1; roots.length < count && i < count * 4; i++) {
    // The areas follow the mesh, so neighbours in the list are neighbours on the head.
    const at = halton(i, 2) * area;
    let low = 0,
      high = sums.length - 1;
    while (low < high) {
      const mid = (low + high) >> 1;
      if (sums[mid] < at) low = mid + 1;
      else high = mid;
    }
    let [u, v] = [halton(i, 3), halton(i, 5)];
    if (u + v > 1) [u, v] = [1 - u, 1 - v];
    const w = [1 - u - v, u, v],
      corners = faces.slice(low * 3, low * 3 + 3);
    const mix = (from: T.BufferAttribute) => corners.reduce((sum, k, j) => sum.addScaledVector(a.fromBufferAttribute(from, k), w[j]), V());
    const p = mix(position),
      n = mix(normal).normalize(),
      deep = rooted(p, edges);
    if (deep < 0.2) continue;
    roots.push({ p, n, deep, top: smoothstep(p.y + 0.012 * smoothstep(p.z, 0, 0.12), 0.712, 0.752), front: smoothstep(p.z, 0.02, 0.12), x: Math.sign(p.x) || 1 });
  }
  return roots;
}

/** How a lock goes, from its root to its tip. */
interface Path {
  points: T.Vector3[];
  outs: T.Vector3[];
}

/** What the strands of one lock look like to the shader. */
export const KIND = { strands: 0, loc: 1, twist: 2, plait: 3, band: 4 } as const;

class Mesh {
  position: number[] = [];
  normal: number[] = [];
  along: number[] = [];
  strand: number[] = [];
  kind: number[] = [];
  index: number[] = [];

  private vertex(p: T.Vector3, n: T.Vector3, along: T.Vector3, u: number, v: number, seed: number, depth: number, kind: number, size: number) {
    this.position.push(p.x, p.y, p.z);
    this.normal.push(n.x, n.y, n.z);
    this.along.push(along.x, along.y, along.z);
    this.strand.push(u, v, seed, depth);
    this.kind.push(kind, size);
    return this.position.length / 3 - 1;
  }
  /** A ribbon that lies on the head like a strip of cloth. `roll` stands it on its edge. */
  ribbon({ points, outs }: Path, width: number, seed: number, depth: number, roll: number, size: number) {
    const last = points.length - 1,
      along = V(),
      across = V(),
      out = V(),
      light = V(),
      p = V();
    let before = -1;
    for (let k = 0; k <= last; k++) {
      along.copy(points[Math.min(last, k + 1)]).sub(points[Math.max(0, k - 1)]).normalize();
      across.crossVectors(along, outs[k]);
      if (across.lengthSq() < 1e-6) across.set(1, 0, 0);
      across.normalize();
      out.crossVectors(across, along).normalize();
      across.applyAxisAngle(along, roll);
      // Lit like the round head it lies on, and a little like the strip it is.
      light.copy(out).multiplyScalar(0.6).addScaledVector(outs[k], 0.7).normalize();
      const v = k / last,
        half = (width / 2) * (0.62 + 0.38 * smoothstep(v, 0, 0.2)) * (1 - 0.52 * v * v * v);
      const at = this.vertex(p.copy(points[k]).addScaledVector(across, -half), light, along, -1, v, seed, depth, KIND.strands, size);
      this.vertex(p.copy(points[k]).addScaledVector(across, half), light, along, 1, v, seed, depth, KIND.strands, size);
      if (before >= 0) this.index.push(before, before + 1, at, at, before + 1, at + 1);
      before = at;
    }
  }
  /** A round cord: a loc, a twist or one strand of a plait. `thick` is its radius along the way. */
  cord({ points, outs }: Path, thick: (v: number) => number, seed: number, kind: number, size: number, sides = 6, flat = 1) {
    const last = points.length - 1,
      along = V(),
      across = V(),
      out = V(),
      n = V(),
      p = V();
    let before = -1;
    for (let k = 0; k <= last; k++) {
      along.copy(points[Math.min(last, k + 1)]).sub(points[Math.max(0, k - 1)]).normalize();
      across.crossVectors(along, outs[k]);
      if (across.lengthSq() < 1e-6) across.set(1, 0, 0);
      across.normalize();
      out.crossVectors(across, along).normalize();
      const v = k / last,
        r = thick(v),
        first = this.position.length / 3;
      for (let s = 0; s <= sides; s++) {
        const a = (s / sides) * Math.PI * 2;
        n.copy(out).multiplyScalar(Math.cos(a) * flat).addScaledVector(across, Math.sin(a));
        p.copy(points[k]).addScaledVector(n, r);
        this.vertex(p, n.normalize(), along, (s / sides) * 2 - 1, v, seed, 0.5 + 0.5 * Math.cos(a), kind, size);
      }
      if (before >= 0) for (let s = 0; s < sides; s++) this.index.push(before + s, before + s + 1, first + s, first + s, before + s + 1, first + s + 1);
      before = first;
    }
  }
  /** A strip of cloth between rows of points. */
  sheet(rows: T.Vector3[][], outs: T.Vector3[][], kind: number) {
    const wide = rows[0].length,
      along = V();
    const first = this.position.length / 3;
    rows.forEach((row, i) =>
      row.forEach((p, k) => {
        along.copy(rows[Math.min(rows.length - 1, i + 1)][k]).sub(rows[Math.max(0, i - 1)][k]).normalize();
        this.vertex(p, outs[i][k], along, (k / (wide - 1)) * 2 - 1, i / (rows.length - 1), 0.5, 1, kind, 0.6);
        if (!i || !k) return;
        const at = first + i * wide + k;
        this.index.push(at - wide - 1, at - wide, at - 1, at - 1, at - wide, at);
      }),
    );
  }
  geometry() {
    const g = new T.BufferGeometry(),
      n = this.position.length / 3;
    g.setAttribute("position", new T.Float32BufferAttribute(this.position, 3));
    g.setAttribute("normal", new T.BufferAttribute(Int8Array.from(this.normal, (v) => Math.round(v * 127)), 3, true));
    g.setAttribute("along", new T.BufferAttribute(Int8Array.from(this.along, (v) => Math.round(v * 127)), 3, true));
    g.setAttribute("strand", new T.Float32BufferAttribute(this.strand, 4));
    g.setAttribute("kind", new T.Float32BufferAttribute(this.kind, 2));
    // The head carries the hair. What hangs below the chin goes with the neck and the back.
    const bones = new Uint8Array(n * 4),
      weights = new Uint8Array(n * 4);
    for (let i = 0; i < n; i++) {
      const y = this.position[i * 3 + 1],
        neck = Math.round(255 * 0.8 * (1 - smoothstep(y, 0.53, 0.61))),
        chest = Math.round(neck * (1 - smoothstep(y, 0.44, 0.55)));
      bones.set([HEAD, NECK, CHEST], i * 4);
      weights.set([255 - neck, neck - chest, chest], i * 4);
    }
    g.setAttribute("skinIndex", new T.BufferAttribute(bones, 4));
    g.setAttribute("skinWeight", new T.BufferAttribute(weights, 4, true));
    g.setIndex(n < 65536 ? new T.Uint16BufferAttribute(this.index, 1) : new T.Uint32BufferAttribute(this.index, 1));
    g.boundingSphere = new T.Sphere(V(), 1.3);
    return g;
  }
}

/** Grows all the locks of a style. `fine` from 0 to 1 is how many of them, and how round their curves. */
/** Half the width of what goes round the head, where it lies, and how far from the skin. */
const BANDS = { headband: 0.0085, bandana: 0.0165, alice_band: 0.0042 };
type Band = NonNullable<Hairdo["band"]>;
/** Metres from the middle line of the band: round the forehead, or from ear to ear over the top. */
const offBand = (band: Band, p: T.Vector3) => (band === "alice_band" ? p.z - 0.052 - 0.3 * (p.y - 0.72) : p.y - 0.7268 - 0.11 * (p.z - 0.05));

function wrap(mesh: Mesh, bust: Bust, band: Band, out: number, fine: number) {
  const half = BANDS[band],
    steps = Math.round(lerp(40, 96, fine)),
    over = band === "alice_band";
  const across = [-1, -0.97, -0.5, 0, 0.5, 0.97, 1],
    rows: T.Vector3[][] = [],
    outs: T.Vector3[][] = [];
  for (let i = 0; i <= steps; i++) {
    const t = over ? lerp(-0.56, 0.56, i / steps) * Math.PI : (i / steps) * Math.PI * 2;
    const line: T.Vector3[] = [],
      ways: T.Vector3[] = [];
    for (const c of across) {
      const p = over ? V(Math.sin(t) * 0.09, 0.7 + 0.1 * Math.cos(t), 0.05) : V(Math.sin(t) * 0.09, 0.727, 0.05 + Math.cos(t) * 0.11),
        n = V();
      // To the skin, and back to its own line, until both are right
      for (let k = 0; k < 5; k++) {
        if (over) p.z = 0.052 + 0.3 * (p.y - 0.72) + c * half;
        else p.y = 0.7268 + 0.11 * (p.z - 0.05) + c * half;
        const far = bust.head(p, n, false);
        p.addScaledVector(n, (Math.abs(c) === 1 ? 0 : out + 0.0012 * (1 - c * c)) - far);
      }
      line.push(p);
      ways.push(n);
    }
    rows.push(line);
    outs.push(ways);
  }
  mesh.sheet(rows, outs, KIND.band);
}

export function groom(bust: Bust, roots: Root[], { clip, locks: own, band }: Hairdo, edges: Edges, fine: number, seed = 1) {
  const locks: Locks = own ?? { reach: "top", flow: "back", length: [0, 0, 0, 0], rise: [0, 0, 0], density: 0 };
  const mesh = new Mesh(),
    random = randomStream(seed * 7919 + 13);
  const [front, crown, sides, back] = locks.length,
    [riseFront, riseCrown, riseSides] = locks.rise;
  // An alice band lies on top of the hair, the others hold it down.
  const tight = band === "alice_band" ? undefined : band;
  const pressed = clamp(0.35 * riseSides, 0.0025, 0.006) + 0.35 * clip.side;
  const covers = (locks.reach ?? "all") === "all",
    part = locks.part ?? 0;
  const ears = covers && !locks.tucked;
  const noise = (p: T.Vector3, size: number, k: number) => Math.sin(p.x / size + k) * 0.5 + Math.sin(p.z / size + p.y / size / 1.3 + k * 2.1) * 0.5;

  /** How much of a full lock grows here: none where the clippers went. */
  const share = (r: Root) => {
    if (tight && (locks.flow === "out" || locks.flow === "up") && Math.abs(offBand(tight, r.p)) < BANDS[tight] + 0.005) return 0;
    if (locks.reach === "top") return smoothstep(r.top, 0.25, 0.85);
    if (locks.reach === "strip") return 1 - smoothstep(Math.abs(r.p.x), 0.012, 0.024);
    if (locks.reach === "rim") return 1 - smoothstep(r.p.y, 0.7, 0.735);
    return 1;
  };
  const lengthAt = (r: Root) => {
    const behind = smoothstep(0.05 - r.p.z, 0, 0.07);
    return lerp(lerp(sides, back, behind), lerp(crown, front, smoothstep(r.p.z, 0.055, 0.125)), r.top);
  };
  const riseAt = (r: Root) => lerp(riseSides, lerp(riseCrown, riseFront, smoothstep(r.p.z, 0.05, 0.13)), r.top);

  /** Hair that falls over the forehead. */
  const falls = (r: Root) => !!locks.fringe && r.top > 0.15 && r.p.z > 0.085;

  /** The way the comb went at this point of the head. */
  const combed = (p: T.Vector3, r: Root, out: T.Vector3, flow = locks.flow) => {
    const top = smoothstep(p.y, 0.715, 0.77),
      behind = smoothstep(0.05 - p.z, 0, 0.06);
    const away = Math.sign(r.p.x - part) || 1;
    switch (flow) {
      case "forward":
        return out.set(p.x * 2, -0.35 - 0.8 * (1 - top), lerp(1, 0.25, 1 - top) * (1 - behind * 0.7));
      case "back":
        return out.set(p.x * 1.2, lerp(-0.55, 0.1, top) - behind * 1.2, -1 + 0.6 * behind);
      case "side": {
        // Over the top to one side, and down on both.
        const over = part > 0 ? -1 : 1,
          far = (r.p.x - part) * over > 0 ? over : -over;
        return out.set(far * (0.35 + 0.9 * top), -1 + top, lerp(-0.1, 0.35, r.front) * top - 0.25 * (1 - top));
      }
      default:
        // To its own side first, so that it falls beside the face and not over it.
        return out.set(away * (0.15 + 1.1 * top * (1 - behind * 0.6) + 1.3 * smoothstep(p.z, 0.05, 0.1) * (1 - smoothstep(Math.abs(p.x), 0.058, 0.08))), -1 + 0.6 * top, lerp(-0.7 * behind, -0.18, r.front));
    }
  };

  /** Lets one lock grow. */
  function grow(r: Root, length: number, rise: number, steps: number, drift: T.Vector3, fringe = false): Path {
    const points = [r.p.clone().addScaledVector(r.n, -0.002)],
      outs = [r.n.clone()];
    const p = r.p.clone(),
      d = V(),
      n = V(),
      want = V(),
      push = V(),
      step = length / steps;
    // What a half-up style leaves out of the tie hangs down.
    const flow = ties.length ? "down" : locks.flow,
      tucked = !!locks.tucked && !ties.length,
      over = ears || (covers && !tucked);
    const stands = flow === "up" || flow === "out";
    combed(p, r, want, flow).addScaledVector(r.n, -want.dot(r.n)).normalize();
    d.copy(r.n).multiplyScalar(stands ? 1 : 0.55).add(want.multiplyScalar(stands ? 0.12 : 0.6)).normalize();
    const behind = r.p.z < 0.06 || random() > (locks.forward ?? 0.35);
    const hem = locks.hem && locks.hem[0] + (locks.hem[1] - locks.hem[0]) * smoothstep(0.1 - r.p.z, 0, 0.12) + 0.05 * (locks.ragged ?? 0.12) * random();
    let free = false;
    for (let k = 1; k <= steps; k++) {
      const v = k / steps;
      let far = bust.head(p, n, over);
      if (stands) {
        want.copy(flow === "up" ? V(r.n.x * (locks.spread ?? 0.6), Math.max(0.5, r.n.y) + 0.4, r.n.z * 0.5 + (locks.lean ?? 0)) : r.n);
        want.addScaledVector(V(0, -1, 0), (locks.weight ?? 0) * v);
        d.lerp(want.normalize(), 0.5).add(drift).normalize();
        p.addScaledVector(d, step);
      } else {
        if (fringe) want.set((part ? -Math.sign(part) * 0.35 * (locks.sweep ?? 0) : 0) + r.p.x * 2 + Math.sign(r.p.x) * 1.6 * smoothstep(Math.abs(r.p.x), 0.028, 0.05), -0.9 + 0.55 * smoothstep(p.y, 0.74, 0.78), 0.8);
        else combed(p, r, want, flow);
        free ||= p.y < 0.672 - 0.02 * r.front && !tucked;
        const fall = free ? 1 : smoothstep(0.7 - p.y, 0, 0.05) * 0.8;
        want.addScaledVector(n, -want.dot(n)).normalize();
        want.lerp(V(0, -1, 0), fall).add(drift);
        // Hair that was cut or parted for it leaves the face open.
        if (!fringe && p.y < 0.735 && p.z > 0.065) want.x += Math.sign(p.x) * 1.8 * (1 - smoothstep(Math.abs(p.x), 0.06, 0.082)) * smoothstep(p.z, 0.065, 0.095);
        d.lerp(want.normalize(), k === 1 ? 0.25 : 0.55).normalize();
        p.addScaledVector(d, step);
        far = bust.head(p, n, over);
        // Up from the root to its own height in the hair, then level, then down with its weight.
        let settled = rise * smoothstep(v, -0.12, locks.roll ?? 0.3) * (1 - (locks.close ?? 0.25) * smoothstep(v, 0.55, 1)) + 0.0015;
        // A short top runs out into the clipped sides.
        if (locks.reach === "top" && !locks.over) settled *= lerp(0.25, 1, smoothstep(p.y, 0.7, 0.75));
        // Pressed flat below a headband
        const under = tight ? 1 - smoothstep(Math.abs(offBand(tight, p)), BANDS[tight] + 0.003, BANDS[tight] + 0.022) : 0;
        settled = Math.min(settled, lerp(settled, pressed, under));
        // Over the forehead hair stands up, not out.
        const high = flow === "back" ? smoothstep(p.z, 0.03, 0.11) * 0.85 : 0;
        if (far < settled) p.addScaledVector(high ? push.set(n.x * (1 - 0.6 * high), n.y + high, n.z * (1 - high)).normalize() : n, settled - far);
        else if (!free) p.addScaledVector(n, (settled - far) * lerp(0.55, 1, under));
        if (p.y < 0.66) {
          const ahead = bust.trunk(p.x, p.y - 0.055) ?? bust.trunk(p.x, p.y),
            here = bust.trunk(p.x, p.y),
            gap = 0.014 + rise * 0.45;
          if (ahead) {
            const goal = behind ? ahead[0] - gap : ahead[1] + gap;
            if (behind ? p.z > goal : p.z < goal) {
              const lean = clamp(goal - p.z, -step * 0.5, step * 0.5);
              p.z += lean;
              d.z += (lean / step) * 0.5;
            }
          }
          if (here) p.z = behind ? Math.min(p.z, here[0] - gap * 0.6) : Math.max(p.z, here[1] + gap * 0.6);
        }
      }
      if (locks.level !== undefined && p.y > locks.level) p.y = lerp(p.y, locks.level, 0.85);
      points.push(p.clone());
      outs.push(n.clone());
      // The scissors
      if (hem !== undefined && p.y < hem) break;
    }
    // No hair bends in a corner.
    if (!stands) for (let pass = 0; pass < 2; pass++) for (let k = 2; k < points.length - 1; k++) points[k].lerp(n.copy(points[k - 1]).add(points[k + 1]).multiplyScalar(0.5), 0.5);
    return { points, outs };
  }

  /** Waves and curls, laid over the way a lock hangs. */
  function wind({ points, outs }: Path, length: number, turn: number, much: number): Path {
    const { wave = 0, pitch = 0.05, coil = 0 } = locks,
      along = V(),
      across = V(),
      last = points.length - 1;
    if (!wave) return { points, outs };
    return {
      outs,
      points: points.map((p, k) => {
        along.copy(points[Math.min(last, k + 1)]).sub(points[Math.max(0, k - 1)]).normalize();
        across.crossVectors(along, outs[k]).normalize();
        const s = (k / last) * length,
          a = (s / pitch) * Math.PI * 2 + turn,
          size = wave * much * smoothstep(s, 0, pitch * 0.8);
        return p.clone().addScaledVector(across, size * (Math.sin(a) - Math.sin(turn) * (1 - coil))).addScaledVector(outs[k], size * (coil * (1 + Math.cos(a)) + 0.25 * (1 - coil) * Math.cos(a)));
      }),
    };
  }

  const curved = (length: number) => clamp(Math.round((locks.wave ? Math.max(6, (length / (locks.pitch ?? 0.05)) * 7) : 4 + length * 34) * lerp(0.6, 1, fine)), 3, 44);
  const shape = locks.shape ?? "strands";
  const ties = (locks.ties ?? []).map((tie) => ({ ...tie, p: V(...tie.at) }));
  const burns = (r: Root) => r.p.z > 0.035 && r.p.y < 0.692;
  const tied = (r: Root) => ties.filter((t) => (t.side ? t.side * r.p.x > 0 : true) && (t.above === undefined || r.p.y > t.above || (r.top > 0.5 && r.front > 0.2)))[0];

  /** Smooth over the head to the tie, and not a millimetre further. */
  function gather(r: Root, tie: Tie & { p: T.Vector3 }, rise: number): Path {
    const steps = Math.round(lerp(6, 12, fine)),
      points = [r.p.clone().addScaledVector(r.n, -0.002)],
      outs = [r.n.clone()],
      n = V(),
      p = V(),
      from = r.p.clone();
    for (let k = 1; k <= steps; k++) {
      const v = k / steps;
      p.lerpVectors(from, tie.p, v);
      const far = bust.head(p, n, false),
        height = rise * Math.sin(Math.PI * Math.min(1, v * 0.9 + 0.1)) + 0.002 + (v > 0.85 ? 0.006 : 0);
      p.addScaledVector(n, height - far);
      if (k === steps) p.lerp(tie.p, 0.7);
      points.push(p.clone());
      outs.push(n.clone());
    }
    return { points, outs };
  }

  // ------------------------------------------------------------- the locks
  const width = (locks.width ?? 0.007) * lerp(1.75, 1, fine),
    count = Math.round(roots.length * lerp(0.34, 1, fine) * (locks.density ?? 1)),
    members = shape === "strands" ? Math.max(1, Math.round((locks.members ?? 2) * lerp(0.6, 1, fine))) : 1;
  const planted = roots.slice(0, count);
  if (locks.rows) cornrows(locks.rows);
  else if (shape === "strands") {
    for (const r of planted) {
      const much = share(r);
      if (much < 0.06 || (burns(r) && (ties.length || locks.tucked))) continue;
      const tie = tied(r);
      const front = falls(r);
      // Longer at the ends, where it meets the sides.
      const full = (front ? locks.fringe! * (1 + 0.8 * smoothstep(Math.abs(r.p.x - part), 0.026, 0.05)) : lengthAt(r)) * lerp(0.35, 1, much) * lerp(0.45, 1, r.deep);
      const turn = locks.coil ? random() * 6.3 : noise(r.p, 0.035, seed) * 2.6;
      for (let m = 0; m < members; m++) {
        // Every lock has its own place in the thickness of the hair.
        const depth = Math.sqrt(random()),
          rise = (front ? Math.min(0.012, riseAt(r)) : riseAt(r)) * lerp(0.3, 1, much) * lerp(0.25, 1, depth);
        const near: Root = m ? { ...r, p: r.p.clone().add(V(random() - 0.5, random() - 0.5, random() - 0.5).multiplyScalar(width * 1.6)) } : r;
        if (m) near.p.addScaledVector(r.n, -bust.head(near.p, V(), false));
        const ragged = locks.ragged ?? 0.12,
          length = full * (1 - ragged * random());
        const roll = (random() - 0.5) * (locks.roughness ?? 0.9),
          tuft = random();
        if (tie) {
          mesh.ribbon(gather(near, tie, rise), width, tuft, depth, roll * 0.5, 0.2);
          continue;
        }
        const loose = locks.loose ?? 0.1,
          drift = V(random() - 0.5, (random() - 0.5) * 0.5, random() - 0.5).multiplyScalar(loose);
        const path = grow(near, length, rise, curved(length), drift, front);
        mesh.ribbon(wind(path, length, turn + (random() - 0.5) * (locks.coil ? 0.9 : 0.5), 0.75 + 0.5 * random()), width * lerp(0.55, 1, r.deep), tuft, depth, roll, length);
      }
    }
  } else {
    // Cords: fewer of them, side by side, each as thick as the scalp between them allows.
    const thick = locks.width ?? 0.0045,
      kind = KIND[shape === "braids" ? "plait" : shape];
    const spots: Root[] = [];
    for (const r of roots) {
      if (share(r) < 0.3 || r.deep < 0.5) continue;
      if (spots.every((s) => s.p.distanceTo(r.p) > thick * (locks.apart ?? 2.5))) spots.push(r);
    }
    for (const r of spots) {
      const tie = tied(r),
        length = lengthAt(r) * (1 - (locks.ragged ?? 0.15) * random()) * lerp(0.6, 1, share(r)),
        rise = riseAt(r) * lerp(0.35, 1, random()),
        drift = V(random() - 0.5, 0, random() - 0.5).multiplyScalar(locks.loose ?? 0.12);
      const path = tie ? gather(r, tie, rise) : wind(grow(r, length, rise, curved(length), drift), length, random() * 6.3, 1);
      mesh.cord(path, (v) => thick * (1 - 0.3 * v) * (v > 0.985 ? 0.4 : 1), random(), kind, tie ? 0.2 : length, fine > 0.7 ? 7 : 5);
    }
  }

  // -------------------------------------------------------- what is tied up
  for (const tie of ties) {
    const out = V();
    bust.head(tie.p, out, false);
    const aim = V(...(tie.aim ?? [out.x, out.y, out.z])).normalize();
    const size = tie.size ?? 0.016;
    if (tie.kind === "bun") bun(tie.p.clone().addScaledVector(aim, size * 0.62), aim, size);
    else tail(tie.p, aim, tie);
    // The elastic round it
    const ring: Path = { points: [], outs: [] },
      e1 = V(0, 1, 0).addScaledVector(aim, -aim.y).normalize(),
      e2 = V().crossVectors(aim, e1),
      wide = tie.kind === "bun" ? size * 0.55 : Math.min(0.013, size * 0.72);
    if (e1.lengthSq() < 0.5) continue;
    for (let k = 0; k <= 16; k++) {
      const a = (k / 16) * Math.PI * 2,
        spoke = e1.clone().multiplyScalar(Math.cos(a)).addScaledVector(e2, Math.sin(a));
      ring.points.push(tie.p.clone().addScaledVector(aim, 0.006).addScaledVector(spoke, wide));
      ring.outs.push(spoke);
    }
    mesh.cord(ring, () => 0.0026, 0.5, KIND.band, 0.05, 5);
  }

  /** Braids flat on the skin, from the forehead to the nape, and what is left of them below it. */
  function cornrows(rows: number) {
    const axis = V(0, 0.1, 0.19).normalize(),
      middle = V(0, 0.69, 0.05),
      upright = V(0, 0.19, -0.1).normalize(),
      thick = locks.width ?? 0.004,
      n = V();
    for (let i = 0; i < rows; i++) {
      const a = ((i + 0.5) / rows - 0.5) * 2.95,
        line: Path = { points: [], outs: [] },
        steps = Math.round(lerp(18, 40, fine));
      for (let k = 2; k < steps; k++) {
        const t = (k / steps) * Math.PI * 0.97;
        const p = middle.clone().addScaledVector(axis, Math.cos(t) * 0.1).addScaledVector(upright, Math.cos(a) * Math.sin(t) * 0.1).addScaledVector(V(1, 0, 0), Math.sin(a) * Math.sin(t) * 0.085);
        const far = bust.head(p, n, false);
        p.addScaledVector(n, thick * 0.45 - far);
        if (rooted(p, edges) < 0.35 || p.y < 0.636) {
          if (line.points.length) break;
          continue;
        }
        line.points.push(p);
        line.outs.push(n.clone());
      }
      if (line.points.length < 4 || line.points[line.points.length - 1].z > 0.04) continue;
      const long = line.points.length * 0.0085,
        loose = lengthAt({ p: line.points[line.points.length - 1], n, top: 0, front: 0, deep: 1, x: 1 }) * (1 - 0.15 * random()),
        seed = random();
      mesh.cord(line, (v) => thick * lerp(0.7, 1, smoothstep(v, 0, 0.12)), seed, KIND.plait, long, fine > 0.7 ? 8 : 6, 0.8);
      const last = line.points[line.points.length - 1],
        tail = grow({ p: last.clone(), n: line.outs[line.outs.length - 1], top: 0, front: 0, deep: 1, x: Math.sign(last.x) || 1 }, loose, 0.004, curved(loose), V(0, -0.3, 0));
      mesh.cord(tail, (v) => thick * (1 - 0.3 * v) * (v > 0.985 ? 0.4 : 1), seed, KIND.plait, loose, 6);
    }
  }

  /** Wound round and round, and pinned. */
  function bun(middle: T.Vector3, axis: T.Vector3, size: number) {
    const e1 = V(1, 0, 0).addScaledVector(axis, -axis.x).normalize(),
      e2 = V().crossVectors(axis, e1),
      turns = Math.round(lerp(60, 170, fine));
    for (let i = 0; i < turns; i++) {
      const up = lerp(-0.75, 0.97, (i + random()) / turns),
        shell = lerp(0.72, 1, Math.sqrt(random())),
        start = random() * 6.3,
        arc = lerp(1.1, 2.4, random()),
        tilt = (random() - 0.5) * 0.5;
      const points: T.Vector3[] = [],
        outs: T.Vector3[] = [];
      for (let k = 0; k <= 8; k++) {
        const a = start + (k / 8) * arc,
          h = clamp(up + tilt * Math.sin(a), -0.95, 0.985),
          r = Math.sqrt(1 - h * h) * (1 + 0.05 * Math.sin(3 * a + 5 * h));
        const o = e1.clone().multiplyScalar(Math.cos(a) * r).addScaledVector(e2, Math.sin(a) * r).addScaledVector(axis, h * 0.78);
        points.push(middle.clone().addScaledVector(o, size * shell));
        outs.push(o.normalize());
      }
      mesh.ribbon({ points, outs }, width * 1.1, random(), shell, (random() - 0.5) * 0.4, 0.2);
    }
    // Something dark inside, so that nobody looks through it.
    for (let k = 0; k < 3; k++) {
      const a = (k / 3) * Math.PI,
        side = e1.clone().multiplyScalar(Math.cos(a)).addScaledVector(e2, Math.sin(a));
      mesh.cord({ points: [-0.6, -0.2, 0.2, 0.6].map((s) => middle.clone().addScaledVector(side, s * size)), outs: Array(4).fill(axis.clone()) }, (v) => size * 0.6 * Math.sin(Math.PI * (0.2 + 0.6 * v)), 0.2, KIND.band, 0, 7);
    }
  }

  /** From the tie down the back: loose, or in one plait. */
  function tail(at: T.Vector3, aim: T.Vector3, tie: Tie) {
    const { length = 0.2, size = 0.016 } = tie,
      steps = Math.round(lerp(8, 18, fine));
    const spine: Path = { points: [at.clone()], outs: [V(0, 0, -1)] },
      p = at.clone(),
      d = aim.clone(),
      n = V();
    for (let k = 1; k <= steps; k++) {
      d.lerp(V(0, -1, -0.02), tie.stiff ?? 0.34).normalize();
      p.addScaledVector(d, length / steps);
      const far = bust.head(p, n, false);
      if (p.y > 0.6 && far < size) p.addScaledVector(n, size - far);
      const trunk = bust.trunk(p.x, p.y);
      // To the front it has to come over the shoulder first.
      const before = bust.trunk(p.x, p.y - 0.05);
      if (tie.front && before && p.z < before[1] + size + 0.01) p.z += Math.min(before[1] + size + 0.01 - p.z, (length / steps) * 0.95);
      else if (trunk) p.z = tie.front ? Math.max(p.z, trunk[1] + size + 0.006) : Math.min(p.z, trunk[0] - size - 0.004);
      spine.points.push(p.clone());
      spine.outs.push(V(0, 0, tie.front ? 1 : -1));
    }
    if (tie.kind === "plait") return plait(spine, length, size);
    if (shape !== "strands") {
      // Cords hang on as cords.
      for (let i = 0; i < Math.round(lerp(14, 26, fine)); i++) mesh.cord(strand(spine, size, length, 0.5), (v) => (locks.width ?? 0.0045) * (1 - 0.3 * v), random(), KIND[shape === "braids" ? "plait" : shape], length, 6);
      return;
    }
    const ribbons = Math.round(lerp(70, 190, fine));
    for (let i = 0; i < ribbons; i++) mesh.ribbon(wind(strand(spine, size, length, 0.28), length, noise(at, 0.03, i % 5), 1), width * 1.15, random(), Math.sqrt(random()), (random() - 0.5) * 2.2, length);
  }
  /** One lock inside a tail. */
  function strand({ points, outs }: Path, size: number, _length: number, ragged: number): Path {
    const a = random() * 6.3,
      r = Math.sqrt(random()),
      cut = 1 - ragged * random();
    const last = points.length - 1;
    const line = points.map((_, k) => {
      const v = (k / last) * cut * last,
        from = Math.floor(v),
        p = points[from].clone().lerp(points[Math.min(last, from + 1)], v - from),
        swell = size * (0.42 + 0.75 * smoothstep(k / last, 0, 0.3) - 0.25 * smoothstep(k / last, 0.6, 1)) * r;
      return p.add(V(Math.cos(a) * swell, 0, Math.sin(a) * swell * 0.75));
    });
    return { points: line, outs: outs.map((o) => o.clone().multiplyScalar(0.6).add(V(Math.cos(a), 0, Math.sin(a))).normalize()) };
  }
  /** Three strands over and under each other. */
  function plait({ points, outs }: Path, length: number, size: number) {
    const last = points.length - 1,
      samples = Math.round((length / 0.0052) * lerp(0.6, 1, fine)),
      across = V(),
      along = V();
    for (let s = 0; s < 3; s++) {
      const line: Path = { points: [], outs: [] };
      for (let k = 0; k <= samples; k++) {
        const v = (k / samples) * last,
          from = Math.min(last - 1, Math.floor(v)),
          p = points[from].clone().lerp(points[from + 1], v - from),
          out = outs[from],
          thin = size * lerp(1, 0.55, k / samples);
        along.copy(points[from + 1]).sub(points[from]).normalize();
        across.crossVectors(along, out).normalize();
        const a = (k / samples) * (length / (size * 3.4)) * Math.PI * 2 + (s * Math.PI * 2) / 3;
        line.points.push(p.addScaledVector(across, Math.sin(a) * thin * 0.62).addScaledVector(out, Math.sin(2 * a) * thin * 0.34));
        line.outs.push(out);
      }
      mesh.cord(line, (v) => size * 0.56 * lerp(1, 0.55, v), random(), KIND.loc, length, fine > 0.7 ? 8 : 6);
    }
    // The end of it, below the last elastic
    const end: Path = { points: [], outs: [] },
      tip = points[last];
    for (let k = 0; k <= 5; k++) {
      end.points.push(tip.clone().add(V(0, -0.008 * k, 0)));
      end.outs.push(outs[last]);
    }
    for (let i = 0; i < 26; i++) mesh.ribbon(strand(end, size * 0.6, 0.04, 0.5), width, random(), random(), (random() - 0.5) * 3, 0.04);
  }
  if (band) wrap(mesh, bust, band, Math.max(!own ? 0 : tight ? pressed + 0.0035 : riseCrown, clip.side * 0.75, clip.top * 0.55) + 0.0006, fine);
  return mesh.geometry();
}
