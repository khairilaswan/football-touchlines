import { randomStream } from "../../screens/career/live/three/surfaces";
import type { Chair } from "../../talk/press3d/guest";
import type { Style } from "../types";

// A local restaurant: its walls, what stands in it, and where people sit. No
// drawing in here. Each town style has floor plans of its own, and the number of
// a restaurant picks one and its measures, so a place looks the same when the
// player comes back. Metres from the middle of the floor: the street is at +z.

const { PI, abs, min, max, hypot, cos, sin } = Math;

/** The two that are built. Every other town style gets the one that is closer to it. */
export type Town = "british" | "mediterranean";
const nearest: Record<Style, Town> = {
  ...{ british: "british", nordic: "british", continental: "british", modern: "british" },
  ...{ mediterranean: "mediterranean", latin: "mediterranean", desert: "mediterranean", tropical: "mediterranean" },
};
export const townOf = (style: Style): Town => nearest[style] ?? "british";

// ------------------------------------------------------------------ measures

export const SEAT = 0.455;
/** Height of every table top. */
export const TOP = 0.75;
/** From the edge of a table to the pelvis of whoever sits at it. */
const REACH = 0.3;
/** From the wall to the pelvis on a bench, and to the front of the bench. */
const ON_BENCH = 0.42;
export const BENCH = { deep: 0.62, back: 1.02 };
/** From the wall to the middle of a table for two or four in front of a bench. */
const BEFORE_BENCH = ON_BENCH + REACH + 0.36;
/** A bar or an open kitchen from the wall: what stands at its back, the way behind the counter, and the counter. */
export const COUNTER = { back: 0.42, way: 0.72, deep: 0.58, height: 1.06 };
const BAR = COUNTER.back + COUNTER.way + COUNTER.deep;
/** One booth: two benches back to back share a wall of this thickness. */
export const BOOTH = { pitch: 2.06, deep: 1.38 };

// ------------------------------------------------------------------ parts

export type Wall = "n" | "e" | "s" | "w";
/** The way from a wall into the room. */
export const facing: Record<Wall, number> = { n: 0, e: -PI / 2, s: PI, w: PI / 2 };

/** A window, or a door of glass to the courtyard. `c` is its middle along the wall, in x or z. */
export interface Hole {
  wall: Wall;
  c: number;
  width: number;
  low: number;
  high: number;
  arch: boolean;
}
/**
 * `bar` has bottles behind it and `kitchen` an oven. `service` is the door to the back. `hearth` is a fireplace, and
 * `wine` a wall of bottles. `tree` and `barrel` stand free.
 */
export type Thing = "bar" | "kitchen" | "service" | "hearth" | "wine" | "bench" | "booths" | "tree" | "barrel" | "dresser";
export interface Feature {
  kind: Thing;
  wall: Wall;
  c: number;
  /** Along the wall, and into the room. */
  width: number;
  deep: number;
  /** Only for what stands free: from its wall to its middle. */
  out?: number;
}
export type Kind = "two" | "four" | "round" | "long";
/** Across, and from one side to the other where people sit. */
export const tops: Record<Kind, [width: number, deep: number]> = { two: [0.74, 0.72], four: [1.26, 0.74], round: [1.04, 1.04], long: [2.02, 0.86] };

export interface Seat extends Chair {
  /** On a bench, so there is no chair. */
  bench: boolean;
}
export interface Table {
  kind: Kind;
  x: number;
  z: number;
  /** Its seats are at both ends of its own z. */
  yaw: number;
  /** Who sits opposite comes next in the list. */
  seats: Seat[];
}
interface Spot {
  kind: Kind;
  x: number;
  z: number;
  yaw: number;
  /** Whether the side at -z is a bench, or both are. */
  bench?: "one" | "both";
}
type Rect = [x0: number, z0: number, x1: number, z1: number];

interface Draft {
  name: string;
  w: number;
  d: number;
  h: number;
  /** The entrance, in the wall to the street. */
  door: number;
  holes: Hole[];
  features: Feature[];
  /** Pillars that carry arches along z. */
  piers: { x: number; z: number[] } | null;
  mine: Spot;
  /** Tables to try, the most important ones first. What does not fit is left out. */
  spots: Spot[];
}
export interface Plan extends Omit<Draft, "spots" | "mine"> {
  town: Town;
  seed: number;
  tables: Table[];
  /** The player's. Its first seat is the player's own, and the second is across. */
  mine: Table;
  /** Just inside the entrance. */
  entry: [x: number, z: number];
  /** Where the food comes out. */
  pass: [x: number, z: number];
  /** Where somebody works behind the counter. */
  post: Chair;
  floor: Floor;
}

// ------------------------------------------------------------------ floor plans

/** Numbers that differ for two seeds next to each other, and for two uses `k` of one seed. */
export function luckOf(seed: number, k: number) {
  let h = Math.imul(seed ^ (k * 0x9e3779b1), 0x85ebca6b);
  h = Math.imul(h ^ (h >>> 13), 0xc2b2ae35);
  h = Math.imul(h ^ (h >>> 16), 0x85ebca6b);
  return randomStream((h ^ (h >>> 15)) >>> 0);
}

type Luck = () => number;
/** Everything that a plan may choose. `size` is that of the town, 0 to 1. */
interface Dice {
  luck: Luck;
  size: number;
}
const between = ({ luck, size }: Dice, from: number, to: number) => from + (to - from) * min(1, luck() * 0.7 + size * 0.3);

/** Tables for two and for four along a bench, from one end to the other. */
function along(wall: "w" | "e" | "n", [w, d]: [number, number], from: number, to: number, luck: Luck): Spot[] {
  const out: Spot[] = [];
  for (let at = from; ; ) {
    const left = to - at,
      kind: Kind = left > 2.6 && luck() < 0.42 ? "four" : left < 1.3 ? "two" : luck() < 0.3 ? "four" : "two",
      wide = tops[kind][0];
    if (left < wide + 0.1) break;
    const c = at + wide / 2 + 0.05,
      [x, z] = place([w, d], wall, c, BEFORE_BENCH);
    out.push({ kind, x, z, yaw: facing[wall], bench: "one" });
    at += wide + 0.34 + 0.12 * luck();
  }
  // The middle first: what gets left out is at the ends.
  return out;
}
/** Places over the free floor, one behind the other. */
function grid(xs: number[], zs: number[], kinds: Kind[], luck: Luck): Spot[] {
  return zs.flatMap((z) => xs.map((x): Spot => ({ kind: kinds[Math.floor(luck() * kinds.length)], x, z, yaw: luck() < 0.5 ? 0 : PI / 2 })));
}

/** An old shop: deep, with one large window, a bench all along one wall and the bar along the other. */
function shop(dice: Dice): Draft {
  const { luck } = dice,
    w = between(dice, 3.15, 3.4),
    d = between(dice, 5.1, 6.2),
    bar = between(dice, 3.1, 3.9),
    fire = d - 2.75;
  return {
    ...{ name: "shop", w, d, h: 3.1 + 0.3 * luck(), door: w - 0.85, piers: null },
    holes: [{ wall: "s", c: -0.64, width: 2 * w - 2.15, low: 0.55, high: 2.62, arch: false }],
    features: [
      { kind: "bar", wall: "e", c: -d + 0.5 + bar / 2, width: bar, deep: BAR },
      { kind: "service", wall: "n", c: w - BAR - 0.72, width: 0.92, deep: 0.1 },
      { kind: luck() < 0.7 ? "hearth" : "dresser", wall: "e", c: fire, width: 1.7, deep: 0.44 },
      { kind: "bench", wall: "w", c: -0.5, width: 2 * d - 1.7, deep: BENCH.deep },
    ],
    mine: { kind: "two", ...corner(-w + BEFORE_BENCH, fire - 0.35), yaw: facing.w, bench: "one" },
    spots: [
      { kind: "round", x: w - 0.44 - 1.16, z: fire, yaw: 0 },
      { kind: "two", x: -0.75, z: d - 0.74, yaw: PI / 2 },
      ...along("w", [w, d], fire + 0.45, d - 1.35, luck),
      ...along("w", [w, d], -d + 0.45, fire - 1.15, luck),
      ...grid([-0.12], [0, 1, 2, 3].map((i) => -d + 1.75 + i * 2.15), ["two", "four", "two"], luck).map((s) => ({ ...s, yaw: 0 })),
    ],
  };
}
/** Wide, with a fire on one side, booths on the other and the bar across the back. */
function hearth(dice: Dice): Draft {
  const { luck } = dice,
    w = between(dice, 4.3, 4.8),
    d = between(dice, 4.05, 4.5),
    booths = 3 * BOOTH.pitch,
    from = -w + 1.75,
    wide = (2 * w - 2.25 - 0.35) / 2;
  return {
    ...{ name: "hearth", w, d, h: 2.95 + 0.25 * luck(), door: -w + 0.95, piers: null },
    holes: [0, 1].map((i) => ({ wall: "s" as const, c: from + wide / 2 + i * (wide + 0.35), width: wide, low: 0.7, high: 2.45, arch: false })),
    features: [
      { kind: "bar", wall: "n", c: -0.35, width: between(dice, 3.2, 3.7), deep: BAR },
      { kind: "service", wall: "n", c: -w + 1.05, width: 0.92, deep: 0.1 },
      { kind: "booths", wall: "e", c: -d + 0.2 + booths / 2, width: booths, deep: BOOTH.deep },
      { kind: "hearth", wall: "w", c: -0.2, width: 1.9, deep: 0.46 },
    ],
    mine: { kind: "two", ...corner(w - 1.45, d - 0.78), yaw: -PI / 2 },
    spots: [
      ...[1, 0, 2].map((i): Spot => ({ kind: "four", x: w - 0.68, z: -d + 0.2 + (i + 0.5) * BOOTH.pitch, yaw: 0, bench: "both" })),
      { kind: "round", x: -w + 0.46 + 1.18, z: -0.2, yaw: 0 },
      { kind: "two", x: from + wide * 0.5, z: d - 0.78, yaw: PI / 2 },
      ...grid([-0.55, 1.15], [0.1, 2.0], ["round", "four", "two"], luck),
      { kind: "two", x: -w + 0.55, z: 1.9, yaw: 0 },
    ],
  };
}
/** On a corner, with windows to both streets, a bench below them and a long table in the middle. */
function corner_house(dice: Dice): Draft {
  const { luck } = dice,
    w = between(dice, 3.85, 4.3),
    d = between(dice, 4.5, 5.1),
    fire = 0.5,
    span = (d - 0.6 + 1.5 - 0.4) / 2;
  return {
    ...{ name: "corner", w, d, h: 3.15 + 0.25 * luck(), door: w - 0.95, piers: null },
    holes: [
      { wall: "s", c: (-w + 0.5 + w - 1.75) / 2, width: 2 * w - 2.25, low: 0.62, high: 2.6, arch: false },
      ...[0, 1].map((i) => ({ wall: "w" as const, c: -1.5 + span / 2 + i * (span + 0.4), width: span, low: 1.18, high: 2.6, arch: false })),
    ],
    features: [
      { kind: "bar", wall: "n", c: -0.1, width: between(dice, 3, 3.5), deep: BAR },
      { kind: "service", wall: "n", c: w - 0.95, width: 0.92, deep: 0.1 },
      { kind: luck() < 0.6 ? "hearth" : "dresser", wall: "e", c: fire, width: 1.8, deep: 0.44 },
      { kind: "bench", wall: "w", c: 0.05, width: 2 * d - 1.5, deep: BENCH.deep },
    ],
    mine: { kind: "two", ...corner(-w + BEFORE_BENCH, 1.05), yaw: facing.w, bench: "one" },
    spots: [
      { kind: "long", x: -0.05, z: 1.15, yaw: PI / 2 },
      { kind: "round", x: w - 0.44 - 1.18, z: fire, yaw: 0 },
      ...along("w", [w, d], 1.05 + 0.85, d - 0.8, luck),
      ...along("w", [w, d], -d + 0.85, 1.05 - 0.85, luck),
      { kind: "two", x: w - 0.6, z: 2.55, yaw: 0 },
      ...grid([-0.9, 1.1], [-1.75], ["two", "round"], luck),
      { kind: "two", x: -0.4, z: d - 0.72, yaw: PI / 2 },
    ],
  };
}

/** Two aisles with a row of arches between them, and the open kitchen at the end. */
function arcade(dice: Dice): Draft {
  const { luck } = dice,
    w = between(dice, 3.6, 3.85),
    d = between(dice, 5.1, 6),
    n = 3,
    first = -d + 2.55,
    step = (d - 0.25 - first) / n;
  return {
    ...{ name: "arcade", w, d, h: 3.4, door: w - 1.15, piers: { x: 1.02, z: Array.from({ length: n }, (_, i) => first + i * step) } },
    holes: [
      { wall: "s", c: -1.35, width: 2.3, low: 0.5, high: 2.7, arch: true },
      ...[0, 1].map((i) => ({ wall: "w" as const, c: 0.15 + i * 2.5, width: 1.25, low: 1.22, high: 2.72, arch: true })),
    ],
    features: [
      { kind: "kitchen", wall: "n", c: -1.15, width: 2 * w - 2.9, deep: BAR + 0.1 },
      { kind: "service", wall: "n", c: w - 0.95, width: 0.92, deep: 0.1 },
      { kind: "bench", wall: "w", c: 0.85, width: 2 * d - 3.1, deep: BENCH.deep },
      { kind: "wine", wall: "e", c: -0.4, width: 1.7, deep: 0.1 },
    ],
    mine: { kind: "two", ...corner(-w + BEFORE_BENCH, 1.25), yaw: facing.w, bench: "one" },
    spots: [
      ...along("w", [w, d], 1.25 + 0.85, d - 0.85, luck),
      ...along("w", [w, d], first + 0.2, 1.25 - 0.85, luck),
      ...[0.5, 1.5, 2.5].map((i): Spot => ({ kind: luck() < 0.5 ? "four" : "two", x: -0.42, z: first + 0.25 + i * step, yaw: 0 })),
      ...[0.6, 1.5].map((i): Spot => ({ kind: "two", x: w - 0.5, z: first + i * step + 0.2, yaw: 0 })),
    ],
  };
}
/** Square and light, with three doors to a courtyard and a tree between the tables. */
function patio(dice: Dice): Draft {
  const { luck } = dice,
    w = between(dice, 4.4, 4.8),
    d = between(dice, 4.2, 4.6),
    step = (2 * d - 1.3) / 3;
  return {
    ...{ name: "patio", w, d, h: 3.3, door: w - 1.05, piers: null },
    holes: [
      ...[-1, 0, 1].map((i) => ({ wall: "w" as const, c: i * step - 0.1, width: 1.45, low: 0.02, high: 2.55, arch: true })),
      ...[0, 1].map((i) => ({ wall: "s" as const, c: -w + 1.75 + i * 2.5, width: 1.5, low: 0.85, high: 2.5, arch: true })),
    ],
    features: [
      { kind: "kitchen", wall: "e", c: -0.95, width: between(dice, 3.5, 4), deep: BAR + 0.1 },
      { kind: "service", wall: "n", c: w - BAR - 0.8, width: 0.92, deep: 0.1 },
      { kind: "bench", wall: "n", c: -1.35, width: 2 * w - 4.2, deep: BENCH.deep },
      { kind: "tree", wall: "n", c: -0.25, width: 0.95, deep: 0.95, out: d + 0.35 },
    ],
    mine: { kind: "two", ...corner(-w + 1.65, 0.95), yaw: PI },
    spots: [
      ...along("n", [w, d], -w + 0.55, w - 3.35, luck),
      { kind: "four", x: -w + 1.8, z: 2.95, yaw: PI / 2 },
      { kind: "round", x: 1.35, z: -0.1, yaw: 0 },
      { kind: "round", x: 0.75, z: 2.35, yaw: 0 },
      ...grid([-1.9, 1.5], [-1.3, 1.9], ["two", "four"], luck),
      { kind: "two", x: w - 0.55, z: 2.15, yaw: 0 },
    ],
  };
}
/** A wine cellar at street level: a tiled bar, bottles in the walls and one long table to share. */
function bodega(dice: Dice): Draft {
  const { luck } = dice,
    w = between(dice, 3.85, 4.2),
    d = between(dice, 4.6, 5.3);
  return {
    ...{ name: "bodega", w, d, h: 3.25, door: -w + 1.1, piers: null },
    holes: [0, 1].map((i) => ({ wall: "s" as const, c: -w + 2.75 + 0.95 + i * 2.25, width: 1.75, low: 0.7, high: 2.6, arch: true })),
    features: [
      { kind: "bar", wall: "e", c: -0.95, width: between(dice, 3.6, 4.2), deep: BAR },
      { kind: "service", wall: "n", c: w - BAR - 0.75, width: 0.92, deep: 0.1 },
      { kind: "wine", wall: "n", c: -1.35, width: 3.3, deep: 0.1 },
      { kind: "bench", wall: "w", c: -0.75, width: 2 * d - 2.9, deep: BENCH.deep },
      { kind: "barrel", wall: "e", c: d - 1.75, width: 0.62, deep: 0.62, out: 0.5 },
      { kind: "barrel", wall: "e", c: d - 0.95, width: 0.62, deep: 0.62, out: 0.62 },
    ],
    mine: { kind: "two", ...corner(-w + BEFORE_BENCH, 0.35), yaw: facing.w, bench: "one" },
    spots: [
      { kind: "long", x: 0.3, z: 0.55, yaw: PI / 2 },
      ...along("w", [w, d], 0.35 + 0.85, d - 2.25, luck),
      ...along("w", [w, d], -d + 0.75, 0.35 - 0.85, luck),
      { kind: "two", x: 1.5, z: d - 0.75, yaw: PI / 2 },
      ...grid([-0.15], [-2, 2.75], ["round", "four", "two"], luck),
    ],
  };
}
const corner = (x: number, z: number) => ({ x, z });
const plans: Record<Town, ((dice: Dice) => Draft)[]> = { british: [shop, hearth, corner_house], mediterranean: [arcade, patio, bodega] };
/** How many floor plans a town style has. */
export const variants = (town: Town) => plans[town].length;

// ------------------------------------------------------------------ places

/** A place `out` metres from a wall. */
export function place([w, d]: [number, number], wall: Wall, c: number, out: number): [x: number, z: number] {
  return wall === "n" ? [c, -d + out] : wall === "s" ? [c, d - out] : wall === "w" ? [-w + out, c] : [w - out, c];
}
/** From the space of something at (x, z) that is turned by `yaw`. */
export const turned = ({ x, z, yaw }: { x: number; z: number; yaw: number }, a: number, b: number): [x: number, z: number] => [x + a * cos(yaw) + b * sin(yaw), z - a * sin(yaw) + b * cos(yaw)];

function lay({ kind, x, z, yaw, bench }: Spot): Table {
  const half = tops[kind][1] / 2 + REACH;
  const at = (a: number, b: number, way: number, soft = false): Seat => {
    const [sx, sz] = turned({ x, z, yaw }, a, b);
    return { x: sx, z: sz, floor: 0, seat: SEAT, yaw: yaw + way, bench: soft };
  };
  const pair = (a: number) => [at(a, -half, 0, !!bench), at(a, half, PI, bench === "both")];
  const seats =
    kind === "two" ? pair(0)
    : kind === "four" ? [-0.32, 0.32].flatMap(pair)
    : kind === "long" ? [-0.64, 0, 0.64].flatMap(pair)
    : [at(0, -half, 0), at(0, half, PI), at(-half, 0, PI / 2), at(half, 0, -PI / 2)];
  return { kind, x, z, yaw, seats };
}

const around = (x: number, z: number, a: number, b: number): Rect => [x - a, z - b, x + a, z + b];
/** The floor that a table and its chairs need. */
export function footprint({ kind, x, z, yaw, seats }: Pick<Table, "kind" | "x" | "z" | "yaw" | "seats">): Rect[] {
  const [a, b] = tops[kind].map((v) => v / 2),
    across = abs(sin(yaw)) > 0.5;
  return [
    around(x, z, across ? b : a, across ? a : b),
    ...seats.map((s) => {
      // The chair reaches further back than forward.
      const [cx, cz] = turned(s, 0, -0.03);
      return around(cx, cz, 0.24, 0.24);
    }),
  ];
}
export function ground({ w, d }: Pick<Plan, "w" | "d">, { wall, c, width, deep, out }: Feature): Rect {
  const [x, z] = place([w, d], wall, c, out ?? deep / 2),
    side = wall === "e" || wall === "w";
  return around(x, z, (side ? deep : width) / 2, (side ? width : deep) / 2);
}
const touch = (a: Rect, b: Rect, gap: number) => a[0] < b[2] + gap && b[0] < a[2] + gap && a[1] < b[3] + gap && b[1] < a[3] + gap;

// ------------------------------------------------------------------ the floor

export type Way = [x: number, z: number][];
const CELL = 0.1;
/** Half the width of somebody who walks between tables, a little sideways where it is narrow. */
const BODY = 0.21;

/** Where somebody can walk. */
export class Floor {
  private readonly nx: number;
  private readonly nz: number;
  private readonly shut: Uint8Array;
  constructor(
    private readonly w: number,
    private readonly d: number,
    private readonly blocks: Rect[],
  ) {
    this.nx = Math.round((2 * w) / CELL);
    this.nz = Math.round((2 * d) / CELL);
    const { nx, nz } = this,
      shut = (this.shut = new Uint8Array(nx * nz));
    const close = ([x0, z0, x1, z1]: Rect) => {
      const [i0, i1] = [x0, x1].map((x) => Math.round((x + w) / CELL)),
        [j0, j1] = [z0, z1].map((z) => Math.round((z + d) / CELL));
      for (let j = max(0, j0); j < min(nz, j1); j++) shut.fill(1, j * nx + min(nx, max(0, i0)), j * nx + min(nx, max(0, i1)));
    };
    // A cell counts when its middle is free, see `free`.
    for (const [x0, z0, x1, z1] of blocks) close([x0 - BODY, z0 - BODY, x1 + BODY, z1 + BODY]);
    for (const e of [-1, 1]) {
      close([e * w - BODY, -d, e * w + BODY, d]);
      close([-w, e * d - BODY, w, e * d + BODY]);
    }
  }
  free(x: number, z: number, gap = BODY) {
    if (abs(x) > this.w - gap || abs(z) > this.d - gap) return false;
    return !this.blocks.some(([x0, z0, x1, z1]) => x > x0 - gap && x < x1 + gap && z > z0 - gap && z < z1 + gap);
  }
  private at(k: number): [number, number] {
    return [((k % this.nx) + 0.5) * CELL - this.w, (Math.floor(k / this.nx) + 0.5) * CELL - this.d];
  }
  /** The free cell next to a place, by its number. */
  private cell(x: number, z: number, reach = 1.5, only?: Float32Array) {
    let best = -1,
      least = reach * reach;
    const [i, j, n] = [Math.floor((x + this.w) / CELL), Math.floor((z + this.d) / CELL), Math.ceil(reach / CELL)];
    for (let v = max(0, j - n); v <= min(this.nz - 1, j + n); v++)
      for (let u = max(0, i - n); u <= min(this.nx - 1, i + n); u++) {
        const k = v * this.nx + u;
        if (this.shut[k] || (only && only[k] === Infinity)) continue;
        const [a, b] = this.at(k),
          far = (a - x) ** 2 + (b - z) ** 2;
        if (far < least) [best, least] = [k, far];
      }
    return best;
  }
  /** Metres to walk from a place to every cell. */
  from(x: number, z: number) {
    const far = new Float32Array(this.shut.length).fill(Infinity),
      start = this.cell(x, z);
    if (start < 0) return far;
    far[start] = 0;
    const queue = [[start]];
    // Steps cost 5 or 7, so a list for each cost keeps them in order.
    for (let cost = 0; cost < queue.length; cost++)
      for (const k of queue[cost] ?? []) {
        if (far[k] !== cost) continue;
        const i = k % this.nx,
          j = Math.floor(k / this.nx);
        for (let a = -1; a <= 1; a++)
          for (let b = -1; b <= 1; b++) {
            const [u, v] = [i + a, j + b];
            if ((!a && !b) || u < 0 || v < 0 || u >= this.nx || v >= this.nz) continue;
            const next = v * this.nx + u,
              total = cost + (a && b ? 7 : 5);
            if (this.shut[next] || total >= far[next]) continue;
            far[next] = total;
            (queue[total] ??= []).push(next);
          }
      }
    return far;
  }
  /** The place next to (x, z) that somebody can walk to, when the metres to walk are known. */
  beside(x: number, z: number, far: Float32Array, reach = 1.6): [number, number] | null {
    const k = this.cell(x, z, reach, far);
    return k < 0 ? null : this.at(k);
  }
  /** Whether nothing stands on the straight line. */
  sees([ax, az]: [number, number], [bx, bz]: [number, number], gap = BODY - 0.02) {
    const n = Math.ceil(hypot(bx - ax, bz - az) / 0.05);
    for (let i = 0; i <= n; i++) if (!this.free(ax + ((bx - ax) * i) / (n || 1), az + ((bz - az) * i) / (n || 1), gap)) return false;
    return true;
  }
  /** The way around everything, from corner to corner. */
  way(from: [number, number], to: [number, number]): Way | null {
    const far = this.from(...to);
    let k = this.cell(...from, 1.5, far);
    if (k < 0) return null;
    const cells: Way = [this.at(k)];
    while (far[k] > 0) {
      const i = k % this.nx;
      let next = k;
      for (let a = -1; a <= 1; a++)
        for (let b = -1; b <= 1; b++) {
          const o = k + b * this.nx + a;
          if (i + a < 0 || i + a >= this.nx || o < 0 || o >= far.length) continue;
          if (far[o] < far[next]) next = o;
        }
      if (next === k) break;
      cells.push(this.at((k = next)));
    }
    const out: Way = [cells[0]];
    for (let i = 0; i < cells.length - 1; ) {
      let j = cells.length - 1;
      while (j > i + 1 && !this.sees(cells[i], cells[j])) j--;
      out.push(cells[j]);
      i = j;
    }
    return out;
  }
}

// ------------------------------------------------------------------ the plan

const other: Record<Wall, Wall> = { n: "n", s: "s", e: "w", w: "e" };
/** Left and right change places. */
function mirror(p: Draft): Draft {
  const side = <V extends { wall: Wall; c: number }>(v: V): V => ({ ...v, wall: other[v.wall], c: v.wall === "n" || v.wall === "s" ? -v.c : v.c }),
    spot = (s: Spot): Spot => ({ ...s, x: -s.x, yaw: -s.yaw });
  return { ...p, door: -p.door, holes: p.holes.map(side), features: p.features.map(side), piers: p.piers && { ...p.piers, x: -p.piers.x }, mine: spot(p.mine), spots: p.spots.map(spot) };
}

/** How far from the middle of a table somebody may have to stand. */
const BESIDE: Record<Kind, number> = { two: 1.15, four: 1.15, round: 1.15, long: 1.4 };
/** Half the side of a pillar. */
export const PIER = 0.2;
/** The restaurant with this number. `size` is that of its town, 0 to 100, and `guests` are those at the player's table. */
export function planRoom(seed: number, town: Town, size: number, guests = 1): Plan {
  const luck = luckOf(seed, 1);
  const draw = plans[town][Math.floor(luck() * plans[town].length)],
    flip = luck() < 0.5,
    first = draw({ luck, size: min(1, max(0, size / 100)) }),
    draft = flip ? mirror(first) : first;
  const { w, d, features, piers } = draft,
    fixed = features.map((f) => ground({ w, d }, f)),
    entry = place([w, d], "s", draft.door, 0.75);
  for (const z of piers?.z ?? []) fixed.push(around(piers!.x, z, PIER, PIER));
  // Room to come in, and to open the door to the back.
  const service = features.find((f) => f.kind === "service")!,
    counter = features.find((f) => f.kind === "bar" || f.kind === "kitchen")!,
    kept: Rect[] = [around(...entry, 0.62, 0.75), around(...place([w, d], service.wall, service.c, 0.5), 0.5, 0.5)];
  // The bench behind a table belongs to it.
  const solid = fixed.filter((_, i) => !["bench", "booths"].includes(features[i]?.kind));
  // With two guests the table is a larger one, and nothing else in the room may change for it. So it always keeps that room.
  const mine = lay({ ...draft.mine, kind: guests > 1 ? "four" : "two" }),
    own = lay({ ...draft.mine, kind: "four" }),
    tables: Table[] = [];
  const pass: [number, number] = place([w, d], counter.wall, counter.c + (counter.width / 2 - 0.5) * (counter.c > 0 ? -1 : 1), counter.deep + 0.36);
  const back = place([w, d], service.wall, service.c, 0.5);
  const walkable = (list: Table[]) => {
    const floor = new Floor(w, d, [...fixed, ...list.flatMap(footprint)]),
      far = floor.from(...entry);
    return [pass, back].every(([x, z]) => floor.beside(x, z, far, 0.35)) && list.every((t) => floor.beside(t.x, t.z, far, BESIDE[t.kind]));
  };
  for (const spot of draft.spots) {
    const table = lay(spot),
      needs = footprint(table);
    if (needs.some((r) => r[0] < -w + 0.05 || r[2] > w - 0.05 || r[1] < -d + 0.05 || r[3] > d - 0.05)) continue;
    if (needs.some((r) => solid.some((f) => touch(r, f, 0.03)) || kept.some((f) => touch(r, f, 0)))) continue;
    if ([own, ...tables].some((t) => footprint(t).some((a) => needs.some((b) => touch(a, b, 0.06))))) continue;
    if (walkable([own, ...tables, table])) tables.push(table);
  }
  const post = place([w, d], counter.wall, counter.c, COUNTER.back + COUNTER.way / 2);
  return {
    ...{ name: draft.name, w, d, h: draft.h, door: draft.door, holes: draft.holes, features, piers },
    ...{ town, seed, tables, mine, entry, pass },
    post: { x: post[0], z: post[1], floor: 0, seat: SEAT, yaw: facing[counter.wall] },
    floor: new Floor(w, d, [...fixed, ...[own, ...tables].flatMap(footprint)]),
  };
}

/** The player asked for another table: the one furthest from where they sat, with the face to the room. */
export function quieter(plan: Plan): Plan {
  const { mine, tables } = plan,
    fits = tables.filter((t) => t.seats.length >= mine.seats.length),
    away = (t: Table) => hypot(t.x - mine.x, t.z - mine.z);
  if (!fits.length) return plan;
  const next = fits.reduce((a, b) => (away(b) > away(a) ? b : a)),
    [a, b, ...rest] = next.seats,
    sees = (s: Seat) => -s.x * sin(s.yaw) - s.z * cos(s.yaw);
  // The places come in pairs across from each other.
  const seats = sees(a) >= sees(b) ? next.seats : [b, a, ...(next.kind === "round" ? rest : rest.map((_, i) => rest[i ^ 1]))];
  return { ...plan, mine: { ...next, seats }, tables: tables.map((t) => (t === next ? mine : t)) };
}

/** Free stretches of a wall at the height of the eyes, for pictures and lamps. */
export function stretches({ w, d, holes, features, door }: Plan, wall: Wall): [from: number, to: number][] {
  const half = wall === "n" || wall === "s" ? w : d,
    taken: [number, number][] = [
      ...holes.filter((h) => h.wall === wall).map((h): [number, number] => [h.c - h.width / 2 - 0.12, h.c + h.width / 2 + 0.12]),
      ...features.filter((f) => f.wall === wall && !["bench", "booths", "tree", "barrel"].includes(f.kind)).map((f): [number, number] => [f.c - f.width / 2 - 0.14, f.c + f.width / 2 + 0.14]),
      ...(wall === "s" ? [[door - 0.62, door + 0.62] as [number, number]] : []),
    ].sort((a, b) => a[0] - b[0]);
  const out: [number, number][] = [];
  let at = -half + 0.12;
  for (const [from, to] of [...taken, [half - 0.12, half] as [number, number]]) {
    if (from - at > 0.35) out.push([at, from]);
    at = max(at, to);
  }
  return out;
}
