import { overlap, type Rect } from "../facilities/estate/layout";
import { randomStream } from "../screens/career/live/three/surfaces";
import type { CityView, HomeKind, Style, Venue } from "./types";

// Where everything in a city stands. The same city always gets the same plan,
// whichever of its clubs looks at it. Only the ground of the player's own club
// may be a different one. Metres, with the middle of the city at the origin.
// The model on the screen is smaller than life, see `model`.

export type Site = Pick<CityView, "seed" | "size" | "economy" | "style" | "clubs">;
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
  use: Use | "ground" | "park" | "square" | "retail";
  /** 0 in the middle, 1 at the edge of the city. */
  away: number;
}
export interface Road extends Rect {
  /** The way traffic runs. */
  along: "x" | "z";
  main: boolean;
  bridge: boolean;
}
export interface Ground extends Rect {
  /** Index in the clubs of the view. */
  club: number;
  capacity: number;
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
  grounds: Ground[];
  venues: Record<Venue, Plot>;
  /** Where each kind of home stands, and the flat that the club arranges. */
  homes: Record<HomeKind | "club", Plot>;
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
/** More grounds than this would leave no city. The list on the page names all clubs. */
export const mostGrounds = 6;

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

/** Grounds are drawn at two thirds of their size, so that a city holds them. */
export const pitch = { length: 68, width: 44 };
/** Side lengths of a ground for so many people. */
export function groundSize(capacity: number) {
  const stand = 6 + Math.sqrt(Math.max(0, capacity)) * 0.062;
  return { width: pitch.length + 8 + 2 * stand, depth: pitch.width + 8 + 2 * stand, stand };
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
  /** Takes the free blocks that suit best, together with the streets between them. */
  function claim(width: number, depth: number, away: number, use: Block["use"], bearing?: number): Cell | undefined {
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
          const price = Math.abs(wanted.away - away) + off * 0.9 + (a + b) * 0.22;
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

  // Grounds first, because they need the most room. Each club looks for its own side of the city.
  const grounds: Ground[] = [];
  const mine = site.clubs.findIndex((c) => c.mine);
  const order = [mine, ...site.clubs.map((_, i) => i).filter((i) => i !== mine)].filter((i) => i >= 0);
  // The side of the city depends on the club, not on who looks.
  const home = between(0, Math.PI * 2);
  let own: Cell | undefined;
  for (const club of order.slice(0, Math.min(mostGrounds, 1 + Math.round(share * 6)))) {
    const { capacity } = site.clubs[club],
      { width, depth } = groundSize(capacity);
    const spot = claim(width + 6, depth + 6, club === mine ? 0.62 : 0.8, "ground", home + club * 2.4);
    if (!spot) continue;
    if (club === mine) own = spot;
    grounds.push({ x: spot.x, z: spot.z, width, depth, club, capacity });
  }
  claim(40, 40, 0, "square");
  for (let i = 0; i < 1 + Math.round(share * 2.4); i++) claim(44, 40, between(0.3, 0.7), "park", between(0, 6));
  const retail = claim(50, 44, 0.86, "retail", between(0, 6));

  // Everything the player can visit or live in gets a place at the end of a row. The south side comes first, because
  // the first camera looks at it.
  const reserved: Rect[] = [];
  /** A free place on the block that suits best: so far from the middle, or close to something. */
  function corner(width: number, depth: number, floors: number, wanted: number | Rect): Plot {
    let best: Plot | undefined,
      cost = Infinity;
    for (const c of cells)
      for (const end of [1, -1])
        for (const side of [1, -1]) {
          const plot = {
            ...{ x: c.x + side * (c.width / 2 - pavement - width / 2), z: c.z + end * (c.depth / 2 - pavement - depth / 2) },
            ...{ width, depth, floors, front: (end > 0 ? 0 : 2) as Front },
          };
          const pad = { ...plot, width: width + 2, depth: depth + 2 };
          if (width + 2 * pavement > c.width || reserved.some((r) => overlap(r, pad))) continue;
          const crowd = reserved.filter((r) => overlap(r, c)).length;
          const far = typeof wanted === "number" ? Math.abs(c.away - wanted) : Math.hypot(plot.x - wanted.x, plot.z - wanted.z) / reach.x;
          const price = far + crowd * 0.13 + (end < 0 ? 0.12 : 0);
          if (price < cost) [best, cost] = [plot, price];
        }
    if (!best) throw new Error("No room in this city");
    reserved.push(best);
    return best;
  }
  const show = retail && Math.min(40, retail.width - 10);
  const venues: CityPlan["venues"] = {
    hotel: corner(24, 14, 5 + Math.round(share * 6), 0),
    restaurant: corner(15, 12, 2, 0),
    estate_agent: corner(12, 11, 2, 0),
    pub: corner(14, 11, 2, own ?? 0.5),
    car_dealer: retail && show ? { x: retail.x, z: retail.z - retail.depth / 2 + 14, width: show, depth: 17, floors: 2, front: 0 } : corner(26, 14, 2, 0.9),
  };
  // Homes of the player. Each looks like its kind.
  const homes: CityPlan["homes"] = {
    city_flat: corner(15, 13, 5 + Math.round(share * 4), 0.25),
    club: corner(18, 12, 4, 0.5),
    terrace: corner(6.5, 9, 2, own ?? 0.6),
    detached: corner(13, 9.5, 2, 0.8),
    villa: corner(19, 11, 2, 1),
  };

  // The rest is for everybody else.
  const buildings: Building[] = [];
  const tall = skyline(site);
  const usual = 2 + Math.round(share * 3);
  const put = (b: Omit<Building, "seed">) => {
    const pad = { ...b, width: b.width + 2, depth: b.depth + 2 };
    if (b.width < 5 || b.depth < 5 || reserved.some((r) => overlap(r, pad))) return;
    buildings.push({ ...b, seed: Math.floor(rng() * 1e9) });
  };
  for (const c of cells) {
    let use: Use = c.away < 0.24 + share * 0.12 ? "centre" : pick(zones[style][c.away < 0.62 + share * 0.06 ? "inner" : "outer"]);
    // Towers stand together, and the block next to them is only half as high.
    if (use === "tower" && !tall) use = "slab";
    if (tall && c.away > 0.05 && c.away < 0.16 + share * 0.24 && rng() < 0.62) use = "tower";
    blocks.push({ x: c.x, z: c.z, width: c.width, depth: c.depth, use, away: c.away });
    fill(c, use);
  }
  function fill(c: Cell, use: Use) {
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
        floors = () => Math.max(2, usual + Math.floor(between(-1, 2)) - (c.away > 0.6 ? 1 : 0));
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
          // A run that would meet the player's own street door gets shorter instead of vanishing.
          for (let n = homes, x = at; n > 0; ) {
            const free = (k: number) => !reserved.some((r) => overlap(r, { x: x + (k * one) / 2, z, width: k * one + 2, depth: deep + 2 }));
            let k = n;
            while (k > 0 && !free(k)) k--;
            if (k > 1) put({ x: x + (k * one) / 2, z, width: k * one, depth: deep, use, floors: 2, homes: k, front });
            const step = Math.max(1, k);
            x += step * one;
            n -= step;
          }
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
  const highest = Math.max(venues.hotel.floors, homes.city_flat.floors, ...buildings.map((b) => b.floors));
  return { seed: site.seed, style, reach, top: highest * storey + 6, blocks, roads, crossings, buildings, grounds, venues, homes, river };
}
