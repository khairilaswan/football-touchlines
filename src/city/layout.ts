import { overlap, type Rect } from "../facilities/estate/layout";
import { randomStream } from "../screens/career/live/three/surfaces";
import type { CityView, Style, Venue } from "./types";

// Where everything in a city stands. The same city always gets the same plan,
// whichever of its clubs looks at it. There are no football grounds in it: the
// club has a map of its own. Metres, with the middle of the city at the origin.
// The model on the screen is smaller than life, see `model`.

export type Site = Pick<CityView, "seed" | "size" | "economy" | "style">;
/** Which side of the building is the front, as a quarter turn from +z. */
export type Front = 0 | 1 | 2 | 3;
export type Use = "tower" | "centre" | "slab" | "terrace" | "house";

export interface Building extends Rect {
  use: Use;
  floors: number;
  front: Front;
  /** Homes side by side under one roof. */
  homes: number;
  /** For the small choices of the drawing: colour, chimney, blind. */
  seed: number;
}
export interface Block extends Rect {
  /** A `place` is the plot of something to visit. */
  use: Use | "park" | "square" | "place" | "retail" | "golf";
  /** 0 in the middle, 1 at the edge of the city. */
  away: number;
}
export interface Road extends Rect {
  /** The way traffic runs. */
  along: "x" | "z";
  main: boolean;
  bridge: boolean;
}
/** A block of the suburbs. They are only seen from far away, so a block and its streets are one thing. */
export interface Suburb extends Rect {
  use: "house" | "terrace" | "slab" | "works" | "park";
  seed: number;
}
export interface Plot extends Rect {
  floors: number;
  front: Front;
}
export interface CityPlan {
  seed: number;
  style: Style;
  /** Half the width and depth of the built-up area. */
  reach: { x: number; z: number };
  /** The tallest roof. */
  top: number;
  blocks: Block[];
  roads: Road[];
  crossings: Rect[];
  buildings: Building[];
  venues: Record<Venue, Plot>;
  /** What lies around a larger city. A small town ends in the fields. */
  suburbs: Suburb[];
  /** Half the width and depth of everything, suburbs included. */
  extent: { x: number; z: number };
  river?: River;
}
export interface River {
  z: number;
  width: number;
  /** Depth of the strip that is kept free for water and banks. */
  band: number;
  phase: number;
}

/** Metres in the scene for a metre of the plan. The light and the fields around were made for a site of some 700 m. */
export const model = 0.6;
/** Height of one floor. */
export const storey = 3.3;
/** Pavement between a building and the kerb. */
const pavement = 3;
const street = 9,
  avenue = 15;

/** The middle of the river at `x`. */
export const riverAt = ({ z, phase }: River, x: number) => z + 9 * Math.sin(x / 130 + phase) + 4 * Math.sin(x / 57 + phase * 2);

/** What stands in the middle, around it and at the edge. A name twice is twice as likely. */
const zones: Record<Style, { inner: Use[]; outer: Use[] }> = {
  british: { inner: ["terrace", "terrace", "terrace", "centre", "slab"], outer: ["house", "house", "house", "terrace"] },
  nordic: { inner: ["slab", "centre", "slab"], outer: ["house", "house", "slab"] },
  continental: { inner: ["centre", "centre", "slab"], outer: ["house", "house", "slab", "terrace"] },
  mediterranean: { inner: ["centre", "centre", "centre", "slab"], outer: ["house", "house", "centre"] },
  latin: { inner: ["centre", "centre", "slab"], outer: ["terrace", "terrace", "house"] },
  desert: { inner: ["centre", "slab"], outer: ["house", "house", "slab"] },
  tropical: { inner: ["centre", "slab", "slab"], outer: ["terrace", "terrace", "house"] },
  modern: { inner: ["slab", "centre", "tower"], outer: ["house", "house", "house", "slab"] },
};

/** Floors of the tallest building. Money and people build up, and some places like to more than others. */
export function skyline({ size, economy, style }: Pick<Site, "size" | "economy" | "style">) {
  const taste = style === "desert" || style === "modern" ? 16 : style === "tropical" || style === "latin" ? 8 : 0;
  const drive = size * 0.62 + economy * 0.38 + taste;
  return drive < 52 ? 0 : Math.round(8 + ((drive - 52) / 50) * 17);
}

interface Cell extends Rect {
  cols: [number, number];
  rows: [number, number];
  away: number;
}

export function planCity(site: Site): CityPlan {
  const rng = randomStream(site.seed >>> 0),
    pick = <V>(list: readonly V[]) => list[Math.floor(rng() * list.length)],
    between = (a: number, b: number) => a + rng() * (b - a);
  rng(); // the first number of a stream follows its seed too closely
  const share = site.size / 100,
    { style } = site;
  const reach = { x: 290 + 270 * share, z: 245 + 195 * share };

  // Streets. Two avenues cross next to the middle block.
  const wet = rng() < (style === "desert" ? 0.2 : 0.62),
    wetRow = rng() < 0.5 ? -1 : 1;
  const line = (limit: number, least: number, most: number, flood?: number) => {
    const middle = between(least, most),
      found = [{ from: -middle / 2, to: middle / 2, wet: false }];
    for (const way of [-1, 1]) {
      let at = middle / 2,
        i = 0;
      while (at < limit) {
        i += way;
        const gap = i === 1 ? avenue : street,
          size = i === flood ? 66 : between(least, most),
          start = at + gap;
        found.push(way > 0 ? { from: start, to: start + size, wet: i === flood } : { from: -start - size, to: -start, wet: i === flood });
        at = start + size;
      }
    }
    return found.sort((a, b) => a.from - b.from);
  };
  const cols = line(reach.x * 0.94, 54, 84),
    rows = line(reach.z * 0.94, 46, 66, wet ? wetRow : undefined);
  const flooded = rows.find((row) => row.wet),
    river: River | undefined = flooded && { z: (flooded.from + flooded.to) / 2, width: 28, band: 66, phase: between(0, 6) };

  // Blocks: the edge of the city is ragged.
  const cell = (a: number, b: number, c: number, d: number): Cell => {
    const [x0, x1, z0, z1] = [cols[a].from, cols[b].to, rows[c].from, rows[d].to],
      [x, z] = [(x0 + x1) / 2, (z0 + z1) / 2];
    return { x, z, width: x1 - x0, depth: z1 - z0, cols: [a, b], rows: [c, d], away: Math.hypot(x / reach.x, z / reach.z) };
  };
  const owner = cols.map(() => rows.map(() => undefined as Cell | undefined));
  let cells: Cell[] = [];
  const inside = ({ x, z, width, depth }: Rect) => Math.abs(x) + width / 2 < 615 && Math.abs(z) + depth / 2 < 470;
  cols.forEach((_, i) =>
    rows.forEach((row, j) => {
      const c = cell(i, i, j, j);
      if (row.wet || !inside(c) || c.away > 0.98 + between(-0.12, 0.08)) return;
      owner[i][j] = c;
      cells.push(c);
    }),
  );
  const blocks: Block[] = [];
  /** Takes the free blocks that suit best, `far` metres from the middle, together with the streets between them. */
  function claim(width: number, depth: number, far: number, use: Block["use"], bearing?: number): Cell | undefined {
    let best: Cell | undefined,
      cost = Infinity;
    for (let i = 0; i < cols.length; i++)
      for (let j = 0; j < rows.length; j++)
        for (const [a, b] of [[0, 0], [1, 0], [0, 1], [1, 1]]) {
          if (i + a >= cols.length || j + b >= rows.length) continue;
          const wanted = cell(i, i + a, j, j + b);
          if (wanted.width < width || wanted.depth < depth) continue;
          let free = true;
          for (let p = i; p <= i + a; p++) for (let q = j; q <= j + b; q++) free &&= cells.includes(owner[p][q]!);
          if (!free) continue;
          const off = bearing === undefined ? 0 : Math.abs(Math.sin((Math.atan2(wanted.z, wanted.x) - bearing) / 2));
          const price = Math.abs(Math.hypot(wanted.x, wanted.z * 1.25) - far) / 220 + off * 0.9 + (a + b) * 0.22;
          if (price < cost) [best, cost] = [wanted, price];
        }
    if (!best) return;
    const { cols: [a, b], rows: [c, d] } = best;
    const gone = new Set<Cell>();
    for (let p = a; p <= b; p++)
      for (let q = c; q <= d; q++) {
        gone.add(owner[p][q]!);
        owner[p][q] = best;
      }
    cells = cells.filter((other) => !gone.has(other));
    blocks.push({ x: best.x, z: best.z, width: best.width, depth: best.depth, use, away: best.away });
    return best;
  }

  // Places to visit come first. Each has a plot of its own near the middle, so that nothing stands in front of it. They
  // lie at the same distance in every city, and on all sides.
  claim(40, 40, 0, "square");
  const side = rng() < 0.5 ? 0 : Math.PI,
    [north, south] = [-Math.PI / 2, Math.PI / 2];
  const plot = (use: Block["use"], far: number, bearing: number, floors: number, width: number, depth: number, room = [46, 46]): Plot => {
    const c = claim(room[0], room[1], far, use, bearing) ?? claim(40, 40, far, use);
    if (!c) throw new Error("No room in this city");
    const [w, d] = [Math.min(width, c.width - 12), Math.min(depth, c.depth - 14)];
    // A forecourt on the south side, where the first camera is.
    return { x: c.x, z: c.z - (c.depth - d) / 2 + 5, width: w, depth: d, floors, front: 0 };
  };
  const course = claim(118, 98, 265, "golf", side + 0.3) ?? claim(100, 46, 265, "golf") ?? claim(46, 98, 265, "golf");
  if (!course) throw new Error("No room for golf in this city");
  const venues: CityPlan["venues"] = {
    hotel: plot("place", 80, north, 7 + Math.round(share * 6), 38, 19),
    restaurant: plot("place", 85, side, 2, 34, 20),
    pub: plot("place", 85, Math.PI - side, 2, 32, 18),
    estate_agent: plot("place", 110, south, 3, 29, 17),
    hospital: plot("place", 175, Math.PI - side - (side ? -0.7 : 0.7), 6, 46, 24, [54, 46]),
    car_dealer: plot("retail", 180, Math.PI - side + (side ? -0.6 : 0.6), 2, 42, 17, [54, 46]),
    golf_club: { x: course.x, z: course.z, width: course.width - 8, depth: course.depth - 8, floors: 1, front: 0 },
  };
  for (let i = 0; i < 1 + Math.round(share * 2.4); i++) claim(44, 40, between(0.45, 0.8) * reach.x, "park", between(0, 6));
  /** Blocks between the first camera and a place have to be low. */
  const hides = (c: Rect) =>
    Object.values(venues).some((v) => c.z > v.z && c.z - v.z < 150 && Math.abs(c.x - v.x - (c.z - v.z) * 0.45) * 2 < c.width + v.width);

  // The rest is for everybody else.
  const buildings: Building[] = [];
  const tall = skyline(site);
  const usual = 2 + Math.round(share * 3);
  const put = (b: Omit<Building, "seed">) => {
    if (b.width < 5 || b.depth < 5) return;
    buildings.push({ ...b, seed: Math.floor(rng() * 1e9) });
  };
  for (const c of cells) {
    let use: Use = c.away < 0.24 + share * 0.12 ? "centre" : pick(zones[style][c.away < 0.62 + share * 0.06 ? "inner" : "outer"]);
    // Towers stand together, and the block next to them is only half as high.
    if (use === "tower" && !tall) use = "slab";
    if (tall && c.away > 0.05 && c.away < 0.16 + share * 0.24 && rng() < 0.62) use = "tower";
    const low = hides(c);
    if (low && (use === "tower" || use === "slab")) use = "centre";
    blocks.push({ x: c.x, z: c.z, width: c.width, depth: c.depth, use, away: c.away });
    fill(c, use, low);
  }
  function fill(c: Cell, use: Use, low: boolean) {
    const west = c.x - c.width / 2 + pavement,
      east = c.x + c.width / 2 - pavement,
      north = c.z - c.depth / 2 + pavement,
      south = c.z + c.depth / 2 - pavement;
    /** Buildings from `from` to `to`, next to each other. */
    const row = (from: number, to: number, least: number, most: number, gap: () => number, each: (mid: number, size: number) => void) => {
      let at = from;
      while (to - at >= least) {
        let size = Math.min(between(least, most), to - at);
        // No sliver at the end.
        if (to - at - size < least) size = to - at;
        each(at + size / 2, size);
        at += size + gap();
      }
    };
    if (use === "tower") {
      const count = c.width > 68 ? 2 : 1;
      for (let i = 0; i < count; i++) {
        const width = Math.min(c.width / count - 8, between(19, 28)),
          depth = Math.min(c.depth - 12, between(19, 27));
        put({
          ...{ x: west + ((i + 0.5) * (east - west)) / count, z: c.z + between(-3, 3), width, depth, use, homes: 1, front: 0 },
          floors: Math.max(7, Math.round(tall * between(0.5, 1) * (1 - c.away * 0.55))),
        });
      }
      return;
    }
    if (use === "slab") {
      const long = c.width > c.depth,
        floors = 4 + Math.round(between(0, 2) + share * 4);
      for (const e of [-1, 1]) {
        const size = (long ? c.width : c.depth) - between(12, 20),
          off = (e * ((long ? c.depth : c.width) - 26)) / 2;
        put(
          long
            ? { x: c.x + between(-3, 3), z: c.z + off, width: size, depth: 12, use, floors, homes: 1, front: e > 0 ? 0 : 2 }
            : { x: c.x + off, z: c.z + between(-3, 3), width: 12, depth: size, use, floors, homes: 1, front: e > 0 ? 1 : 3 },
        );
      }
      return;
    }
    if (use === "centre") {
      const deep = 11.5,
        gap = () => (rng() < 0.12 ? between(3, 6) : 0),
        floors = () => Math.max(2, Math.min(low ? 3 : 99, usual + Math.floor(between(-1, 2)) - (c.away > 0.6 ? 1 : 0)));
      for (const [z, front] of [[south - deep / 2, 0], [north + deep / 2, 2]] as const)
        row(west, east, 9, 19, gap, (x, width) => put({ x, z, width, depth: deep, use, floors: floors(), homes: 1, front }));
      if (c.width > 48 && c.depth > 44)
        for (const [x, front] of [[east - deep / 2, 1], [west + deep / 2, 3]] as const)
          row(north + deep + 1.5, south - deep - 1.5, 8, 17, gap, (z, depth) =>
            put({ x, z, width: deep, depth, use, floors: floors(), homes: 1, front }),
          );
      return;
    }
    const terrace = use === "terrace",
      one = terrace ? 5.6 : between(10.5, 13),
      deep = terrace ? 8.6 : 9,
      garden = terrace ? 1.2 : 4.5;
    for (const [z, front] of [[south - garden - deep / 2, 0], [north + garden + deep / 2, 2]] as const) {
      if (terrace) {
        let at = west + 1;
        while (east - 1 - at >= one * 2) {
          const homes = Math.min(4 + Math.floor(rng() * 5), Math.floor((east - 1 - at) / one));
          put({ x: at + (homes * one) / 2, z, width: homes * one, depth: deep, use, floors: 2, homes, front });
          at += homes * one + between(2.5, 4);
        }
      } else row(west + 2, east - 2, one, one, () => between(4, 7), (x, width) => put({ x, z, width: Math.min(width, 13), depth: deep, use, floors: 2, homes: 1, front }));
    }
  }

  // Streets: a piece runs along each side of a block. Blocks that belong together swallow the one between them.
  const roads: Road[] = [],
    crossings: Rect[] = [];
  const edge = (list: typeof cols, k: number): [number, number] =>
    k === 0 ? [list[0].from - street, list[0].from] : k === list.length ? [list[k - 1].to, list[k - 1].to + street] : [list[k - 1].to, list[k].from];
  const at = (i: number, j: number) => owner[i]?.[j];
  const runsZ = (k: number, j: number) => {
    const [a, b] = [at(k - 1, j), at(k, j)];
    return a !== b;
  };
  const wide = (from: number, to: number) => to - from > street + 1;
  const bridge = (k: number) => {
    const j = rows.findIndex((row) => row.wet);
    return runsZ(k, j - 1) && runsZ(k, j + 1) && (wide(...edge(cols, k)) || (k % 2 === 0 && k > 0 && k < cols.length));
  };
  const hasZ = (k: number, j: number) => (rows[j]?.wet ? bridge(k) : runsZ(k, j)),
    hasX = (i: number, k: number) => at(i, k - 1) !== at(i, k);
  for (let k = 0; k <= cols.length; k++) {
    const [x0, x1] = edge(cols, k);
    rows.forEach((row, j) => {
      if (hasZ(k, j))
        roads.push({ x: (x0 + x1) / 2, z: (row.from + row.to) / 2, width: x1 - x0, depth: row.to - row.from, along: "z", main: wide(x0, x1), bridge: row.wet });
    });
    for (let m = 0; m <= rows.length; m++) {
      const [z0, z1] = edge(rows, m);
      if (k < cols.length && hasX(k, m))
        roads.push({ x: (cols[k].from + cols[k].to) / 2, z: (z0 + z1) / 2, width: cols[k].to - cols[k].from, depth: z1 - z0, along: "x", main: wide(z0, z1), bridge: false });
      const meets = (m > 0 && hasZ(k, m - 1)) || (m < rows.length && hasZ(k, m)) || (k > 0 && hasX(k - 1, m)) || (k < cols.length && hasX(k, m));
      if (meets) crossings.push({ x: (x0 + x1) / 2, z: (z0 + z1) / 2, width: x1 - x0, depth: z1 - z0 });
    }
  }
  const highest = Math.max(venues.hotel.floors, ...buildings.map((b) => b.floors));
  const around = suburbs(site, reach, { cols, rows }, blocks, river);
  return { seed: site.seed, style, reach, top: highest * storey + 6, blocks, roads, crossings, buildings, venues, ...around, river };
}

type Line = { from: number; to: number; wet: boolean };

/** The streets of the city go on into its suburbs, which thin out before the hills. */
function suburbs({ seed, size, style }: Site, reach: CityPlan["reach"], { cols, rows }: { cols: Line[]; rows: Line[] }, blocks: Block[], river?: River) {
  const grown = Math.min(1, Math.max(0, (size - 40) / 50)),
    extent = { x: reach.x + 760 * grown, z: reach.z + 760 * grown },
    found: Suburb[] = [];
  if (!grown) return { suburbs: found, extent };
  const rng = randomStream((seed ^ 0x5b0b) >>> 0),
    phase = rng() * 6;
  /** The same lines, with more of them on both sides. */
  const longer = (list: Line[], limit: number, least: number, most: number) => {
    const all = list.map(({ from, to }) => ({ from, to }));
    for (let first = all[0]; first.from > -limit; all.unshift(first)) first = { from: first.from - street - least - rng() * (most - least), to: first.from - street };
    for (let last = all[all.length - 1]; last.to < limit; all.push(last)) last = { from: last.to + street, to: last.to + street + least + rng() * (most - least) };
    return all;
  };
  const usual = zones[style].outer.map((u) => (u === "centre" || u === "tower" ? "slab" : u));
  const across = longer(rows, extent.z, 46, 66);
  for (const col of longer(cols, extent.x, 54, 84))
    for (const row of across) {
      const [x, z, width, depth] = [(col.from + col.to) / 2, (row.from + row.to) / 2, col.to - col.from, row.to - row.from],
        angle = Math.atan2(z, x),
        // A ragged edge with a few long arms, like that of a real city.
        edge = 0.86 + 0.1 * Math.sin(angle * 3 + phase) + 0.06 * Math.sin(angle * 7 + phase * 2),
        dice = rng(),
        kind = rng(),
        own = Math.floor(rng() * 1e9);
      if (Math.hypot(x / extent.x, z / extent.z) > edge - dice * 0.08) continue;
      const lot = { x, z, width: width + street - 0.1, depth: depth + street - 0.1 };
      if (blocks.some((b) => overlap(b, lot))) continue;
      if (river && [-0.5, 0, 0.5].some((u) => Math.abs(z - riverAt(river, x + u * width)) < depth / 2 + river.band / 2 + 2)) continue;
      found.push({ x, z, width, depth, use: kind < 0.1 ? "park" : kind < 0.16 ? "works" : usual[Math.floor(rng() * usual.length)], seed: own });
    }
  return { suburbs: found, extent };
}
