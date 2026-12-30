import type { Rect } from "./layout";

// A club with an authored 3D model of its ground needs a bigger plot than the 190 x 154 m that
// every other club has. The roads and houses behind and beside the stadium move out, and nothing
// else does. Saved layouts, their rules and the editor keep the plain coordinates of the estate.
// Only what is drawn is spread.

/** Metres that the outer road beside the stadium (`out` is its direction along x) and the road behind it move out. */
export interface Spread {
  out: 1 | -1;
  x: number;
  z: number;
}

/** From here on things move: between the last building of the main grounds and the pavement of the outer road. */
const edge = { x: 200.5, z: 104 };

export function ways({ out, x, z }: Spread) {
  /** Where something at this place of the plain estate is drawn. */
  const X = (v: number) => (v * out > edge.x ? v + out * x : v),
    Z = (v: number) => (v < -edge.z ? v - z : v);
  return {
    X,
    Z,
    /** The other way round. A place on the added land comes out where nothing can stand. */
    plain: (px: number, pz: number) => ({
      x: px * out > edge.x + x ? px - out * x : px * out > edge.x ? out * edge.x : px,
      z: pz < -edge.z - z ? pz + z : pz < -edge.z ? -edge.z : pz,
    }),
    shift: (a: Rect): Rect => ({ ...a, x: X(a.x), z: Z(a.z) }),
    /** A stretch of the main grounds with the land added at its edges. */
    stretch(a: Rect): Rect {
      const wide = (a.x * out + a.width / 2 > 197.9 && x) || 0,
        deep = (a.z - a.depth / 2 < -99.9 && z) || 0;
      return { x: a.x + (out * wide) / 2, z: a.z - deep / 2, width: a.width + wide, depth: a.depth + deep };
    },
    /** The middle of the whole estate, and how much further its corners are from there. */
    middle: { x: (out * x) / 2, z: -z / 2 },
    more: Math.hypot(x, z) / 2,
  };
}

/** What the estate has to know of an authored ground, measured from its model. */
export interface GroundModel {
  /** Where its files are. */
  base: string;
  slug: string;
  /** How far the building reaches from the centre of its pitch: left, right, back, front. */
  reach: [number, number, number, number];
  /** Height of the street above the pitch. */
  street: number;
  /** Half the length and width of the opening that the stands cover, if the pitch lies below the street. */
  well: [number, number];
}

/** The front of the building stands here, between the visitors and the back of its plot. */
const front = 47;
const step = (metres: number) => Math.max(0, Math.ceil(metres / 5) * 5);

/** The plot for a ground on the side `out`: how far the roads move, and where the centre of the pitch comes to lie. */
export function plotFor(out: 1 | -1, [left, right, back, near]: GroundModel["reach"]) {
  const spread: Spread = { out, x: step(right - left - 180), z: step(near - back - 149) };
  return { spread, x: out * (103 + spread.x / 2) - (left + right) / 2, z: front - near };
}
