import { between, stretches, plans, facing, inside, overlap, solids, ways, yawOf, roomAt, type Box, type HomePlan, type Stretch } from "./plans";
import type { HomeLook, Piece } from "./types";

// Everything that can be picked for a home, and the rules for where it goes.
// The save holds places in these lists, so new entries go to the end.

export interface Swatch {
  name: string;
  /** `null` shows the colours of the club. */
  colour: string | null;
}
const list = (text: string): Swatch[] =>
  text.split(", ").map((entry) => {
    const [name, colour] = entry.split(" #");
    return { name, colour: colour === "club" ? null : "#" + colour };
  });

export const paints = list(
  "Chalk white #e9e6dd, Warm cream #e3d6bd, Stone #c9c1b2, Pale blue #b6c5cd, Sage #a9b49a, Forest #3f5347, Terracotta #bf7d5e, Slate blue #55697c, Blush #dcbcae, Midnight #27303f, Charcoal #45474a, Mustard #cfa24c",
);
export const floors = [
  ...list("Oak boards #b08a5e, Walnut boards #6d4a34, White boards #cfc6b7, Oak herringbone #a98055, Stone tiles #b9b2a4"),
  ...list("Slate tiles #4d5357, Wool carpet #c8bda9, Grey carpet #75787b, Black and white tiles #dcd9d0"),
];
export const features = list("Plain paint #e9e6dd, Panelling #d5cfc2, Oak slats #a87c50, Red brick #9a5745, White brick #d8d3c9, Club stripes #club");
export const curtains = [
  ...list("None #1b2430, White linen #e8e4da, Grey linen #8f9294, Navy #2c3c55, Forest #3b5145, Rust #a5563a"),
  { name: "Club", colour: null },
];
export const cloths = [
  ...list("Oatmeal #cdc2ae, Light grey #a7a9a9, Charcoal #44474b, Navy #2b3b55, Forest #35513f, Rust #a9553a, Mustard #c99a3b, Blush #cf9f92"),
  ...list("Tan leather #9a6238, Black leather #202124, White #e6e3db"),
  { name: "Club", colour: null },
];
export const tones = list("Oak #b28a5c, Walnut #6a452e, Black #232427, White #e4e1d8, Brass #b08d4a, Steel #a9aeb1");
export const cupboards = list("White #e3e0d7, Sage #93a289, Navy #2d3b50, Charcoal #3c3f42, Oak #ad8557, Forest #34493d");
export const worktops = list("White stone #dedad1, Black stone #26282a, Oak #a97c4c, Grey stone #8d8f8e");

export type Layer = "floor" | "rug" | "wall" | "ceiling";
export interface Kind {
  name: string;
  group: "Sit" | "Tables" | "Sleep and store" | "Light" | "Football" | "Walls" | "Rugs and plants";
  /** Width, height and depth. It faces along its depth. */
  size: [width: number, height: number, depth: number];
  layer: Layer;
  /** Height of its lower edge on a wall. */
  low?: number;
  /** What the two colours are for. */
  tint?: string;
  tone?: string;
  /** Colours it comes with. */
  first?: [tint: number, tone: number];
  /** It belongs in only one of the two. */
  only?: "home" | "office";
  /** There is always exactly one. It can be moved, but not removed. */
  fixed?: boolean;
}
const floor = (name: string, group: Kind["group"], size: Kind["size"], tint = "", tone = "", first?: Kind["first"]): Kind => ({
  name,
  group,
  size,
  layer: "floor",
  tint,
  tone,
  first,
});

export const kinds = {
  sofa: floor("Sofa", "Sit", [2.2, 0.8, 0.95], "Cloth", "Legs", [0, 0]),
  corner_sofa: floor("Corner sofa", "Sit", [2.75, 0.78, 1.7], "Cloth", "Legs", [1, 2]),
  armchair: floor("Armchair", "Sit", [0.86, 0.82, 0.88], "Cloth", "Legs", [5, 0]),
  lounge_chair: floor("Lounge chair", "Sit", [0.84, 0.88, 0.86], "Cushions", "Shell", [9, 1]),
  pouffe: floor("Pouffe", "Sit", [0.55, 0.4, 0.55], "Cloth", "", [6, 0]),
  coffee_table: floor("Coffee table", "Tables", [1.2, 0.38, 0.65], "", "Wood", [0, 0]),
  round_table: floor("Round coffee table", "Tables", [0.85, 0.36, 0.85], "", "Top", [0, 1]),
  side_table: floor("Side table", "Tables", [0.45, 0.52, 0.45], "", "Top", [0, 2]),
  dining_table: floor("Dining table for six", "Tables", [2, 0.86, 1.85], "Seats", "Wood", [2, 0]),
  round_dining: floor("Round table for four", "Tables", [1.75, 0.86, 1.75], "Seats", "Wood", [0, 0]),
  desk: floor("Desk with screens", "Tables", [1.5, 1.25, 1.35], "Chair", "Wood", [2, 0]),
  tv: floor("Television", "Sleep and store", [1.9, 1.4, 0.44], "", "Wood", [0, 1]),
  sideboard: floor("Sideboard", "Sleep and store", [1.6, 0.78, 0.44], "", "Wood", [0, 0]),
  bookcase: floor("Bookcase", "Sleep and store", [1, 2, 0.34], "", "Wood", [0, 0]),
  bed: { ...floor("Double bed", "Sleep and store", [1.75, 1.1, 2.12], "Headboard", "Legs", [1, 0]), only: "home" },
  bedside: { ...floor("Bedside table and lamp", "Sleep and store", [0.46, 0.86, 0.42], "", "Wood", [0, 0]), only: "home" },
  wardrobe: { ...floor("Wardrobe", "Sleep and store", [1.8, 2.15, 0.62], "", "Doors", [0, 3]), only: "home" },
  drawers: floor("Chest of drawers", "Sleep and store", [1.1, 0.82, 0.48], "", "Wood", [0, 0]),
  fireplace: floor("Fireplace", "Light", [1.4, 1.15, 0.42], "", "Surround", [0, 3]),
  floor_lamp: floor("Floor lamp", "Light", [0.46, 1.62, 0.46], "Shade", "Stand", [10, 4]),
  arc_lamp: floor("Arc lamp", "Light", [0.42, 2.05, 0.42], "", "Stand", [0, 4]),
  pendant: { name: "Pendant lamp", group: "Light", size: [0.5, 0.35, 0.5], layer: "ceiling", tone: "Shade", first: [0, 2] },
  spots: { name: "Ceiling spots", group: "Light", size: [1.2, 0.12, 0.12], layer: "ceiling", tone: "Rail", first: [0, 3] },
  trophy_cabinet: floor("Trophy cabinet", "Football", [1.5, 2.05, 0.44], "", "Frame", [0, 2]),
  tactics_board: floor("Tactics board", "Football", [1.3, 1.85, 0.6], "", "Easel", [0, 0]),
  table_football: floor("Table football", "Football", [1.4, 0.92, 1.15], "", "Table", [0, 1]),
  pool_table: floor("Pool table", "Football", [2.5, 0.82, 1.4], "Cloth", "Wood", [4, 1]),
  exercise_bike: floor("Exercise bike", "Football", [0.55, 1.25, 1.15], "", "", [0, 2]),
  match_ball: floor("Match ball on a stand", "Football", [0.36, 1.12, 0.36], "", "Stand", [0, 2]),
  framed_shirt: { name: "Framed club shirt", group: "Walls", size: [0.82, 1, 0.07], layer: "wall", low: 1.05, tone: "Frame", first: [0, 2] },
  painting: { name: "Painting", group: "Walls", size: [1.1, 0.8, 0.05], layer: "wall", low: 1.2, tint: "Main colour", tone: "Frame", first: [5, 0] },
  tall_painting: { name: "Tall painting", group: "Walls", size: [0.7, 1, 0.05], layer: "wall", low: 1.1, tint: "Main colour", tone: "Frame", first: [3, 2] },
  pitch_print: { name: "Print of a famous move", group: "Walls", size: [0.75, 1.02, 0.04], layer: "wall", low: 1.08, tint: "Paper", tone: "Frame", first: [4, 0] },
  scarf: { name: "Club scarf", group: "Walls", size: [1.35, 0.22, 0.04], layer: "wall", low: 1.75 },
  shelf: { name: "Wall shelf", group: "Walls", size: [1.1, 0.42, 0.24], layer: "wall", low: 1.4, tone: "Wood", first: [0, 0] },
  clock: { name: "Clock", group: "Walls", size: [0.36, 0.36, 0.05], layer: "wall", low: 1.7, tone: "Frame", first: [0, 2] },
  rug: { name: "Rug", group: "Rugs and plants", size: [2.9, 0.02, 2], layer: "rug", tint: "Main colour", tone: "", first: [0, 0] },
  round_rug: { name: "Round rug", group: "Rugs and plants", size: [2.2, 0.02, 2.2], layer: "rug", tint: "Main colour", first: [6, 0] },
  tall_plant: floor("Tall plant", "Rugs and plants", [0.7, 1.75, 0.7], "", "Pot", [0, 3]),
  small_plant: floor("Small plant", "Rugs and plants", [0.42, 0.75, 0.42], "", "Pot", [0, 4]),
  /** The desk, the chair behind it and those of the visitors. See `desk.ts`. */
  office_desk: { ...floor("Your desk", "Tables", [2, 1.15, 2.7], "Chairs", "Wood", [9, 1]), only: "office", fixed: true },
  whiteboard: { name: "Tactics board for the wall", group: "Football", size: [1.5, 1, 0.05], layer: "wall", low: 1, tone: "Frame", first: [0, 5] },
  wall_tv: { name: "Television for the wall", group: "Walls", size: [1.34, 0.78, 0.06], layer: "wall", low: 1.12 },
  filing_cabinet: floor("Filing cabinet", "Sleep and store", [0.46, 1.32, 0.6], "", "Metal", [0, 2]),
} satisfies Record<string, Kind>;
export type KindId = keyof typeof kinds;
export const kindOf = (id: string): Kind | undefined => (kinds as Record<string, Kind>)[id];
export const groups: Kind["group"][] = ["Sit", "Tables", "Sleep and store", "Light", "Football", "Walls", "Rugs and plants"];
export const mostPieces = 80;
/** Whether somebody may add this kind here. */
export const suits = (plan: HomePlan, { only, fixed }: Kind) => !fixed && (!only || only === (plan.office ? "office" : "home"));

/** The floor or wall that a piece takes up. */
export function footprint({ kind, x, z, turn }: Piece): Box {
  const [width, , depth] = kindOf(kind)!.size;
  return { x, z, width, depth, yaw: yawOf(turn) };
}

/** The wall that a piece of a wall hangs on, if it may hang there. */
function hangs(plan: HomePlan, piece: Piece): Stretch | undefined {
  const {
      size: [width, height, depth],
      low = 0,
    } = kindOf(piece.kind)!,
    along = (s: Stretch) => (s.wall.along === "x" ? piece.x : piece.z),
    off = (s: Stretch) => Math.abs((s.wall.along === "x" ? piece.z : piece.x) - s.face) - depth / 2;
  if (low + height > plan.height - 0.1) return;
  return stretches(plan).find((s) => {
    const [from, to] = [along(s) - width / 2, along(s) + width / 2];
    if (facing[s.side] !== piece.turn || roomAt(plan, piece.x, piece.z) !== s.room) return false;
    if (Math.abs(off(s)) > 0.02 || from < s.span[0] - 0.01 || to > s.span[1] + 0.01) return false;
    return !s.holes.some((h) => h.span[0] < to && h.span[1] > from && h.low < low + height && h.high > low);
  });
}

/** Whether a piece may stand or hang where it is. The other pieces are `others`. */
export function fits(plan: HomePlan, piece: Piece, others: Piece[]) {
  const kind = kindOf(piece.kind)!,
    own = footprint(piece);
  const free = () => !others.some((o) => o.id !== piece.id && kindOf(o.kind)?.layer === kind.layer && overlap(own, footprint(o)));
  if (kind.layer === "wall") return !!hangs(plan, piece) && free();
  if (kind.size[1] > plan.height || !inside(plan, own)) return false;
  if (kind.layer !== "floor") return !between(plan).some((s) => overlap(own, s)) && (kind.layer === "rug" || free());
  return !solids(plan).some((s) => overlap(own, s)) && !ways(plan).some((s) => overlap(own, s)) && free();
}

const snap = (v: number, step = 0.05) => Math.round(v / step) * step;
const clamp = (v: number, low: number, high: number) => Math.min(high, Math.max(low, v));

/** The same piece at the place nearest to (x, z) that suits it: on a wall, or pushed against one that is close. */
export function settle(plan: HomePlan, piece: Piece, x: number, z: number): Piece {
  const kind = kindOf(piece.kind)!,
    [width, , depth] = kind.size;
  if (kind.layer === "wall") {
    let best = { ...piece, x, z },
      cost = Infinity;
    for (const s of stretches(plan)) {
      const run = s.wall.along === "x",
        inward = s.side === "n" || s.side === "w" ? 1 : -1;
      if (s.span[1] - s.span[0] < width) continue;
      const across = s.face + (inward * depth) / 2,
        put = (along: number) => {
          const at = { ...piece, turn: facing[s.side], x: run ? along : across, z: run ? across : along },
            far = Math.hypot(at.x - x, at.z - z);
          if (far < cost && hangs(plan, at)) [best, cost] = [at, far];
        };
      const edge = width / 2;
      put(clamp(snap(run ? x : z), s.span[0] + edge, s.span[1] - edge));
      for (const h of s.holes) for (const at of [h.span[0] - edge, h.span[1] + edge]) if (at - edge >= s.span[0] && at + edge <= s.span[1]) put(at);
    }
    return best;
  }
  const at = { ...piece, x: snap(x), z: snap(z) };
  if (kind.layer === "ceiling" || kind.layer === "rug") return keep(plan, at);
  // Less than a hand's width from a wall means against the wall.
  const quarter = piece.turn % 2 === 0,
    room = roomAt(plan, x, z);
  if (quarter && room) {
    const [w, d] = piece.turn % 4 ? [depth, width] : [width, depth];
    for (const [axis, half] of [["x", w / 2], ["z", d / 2]] as const)
      for (const [edge, way] of [[room[axis][0], 1], [room[axis][1], -1]] as const)
        if ((at[axis] - edge) * way < half + 0.12) at[axis] = edge + way * half;
  }
  return keep(plan, at);
}

/** Not outside the home. */
function keep(plan: HomePlan, piece: Piece): Piece {
  const { width, depth, yaw } = footprint(piece),
    [c, s] = [Math.abs(Math.cos(yaw)), Math.abs(Math.sin(yaw))],
    [w, d] = [plan.half.x - (width * c + depth * s) / 2, plan.half.z - (width * s + depth * c) / 2];
  return { ...piece, x: clamp(piece.x, -w, w), z: clamp(piece.z, -d, d) };
}

export const nextId = (pieces: Piece[]) => pieces.reduce((n, p) => Math.max(n, p.id), 0) + 1;

/** A new piece in the free place nearest to (x, z). `undefined` when there is none. */
export function place(plan: HomePlan, pieces: Piece[], kind: KindId, x: number, z: number): Piece | undefined {
  const [tint, tone] = (kinds[kind] as Kind).first ?? [0, 0],
    fresh: Piece = { id: nextId(pieces), kind, x, z, turn: 0, tint, tone };
  // A piece may have to turn to fit.
  return around(x, z, (x, z) => [0, 2].map((turn) => settle(plan, { ...fresh, turn }, x, z)).find((at) => fits(plan, at, pieces)), () => true, 40);
}

/** Try places in growing rings around (x, z) until one is good. */
function around(x: number, z: number, at: (x: number, z: number) => Piece | undefined, good: (piece: Piece) => boolean, rings: number) {
  for (let ring = 0; ring < rings; ring++)
    for (let i = 0; i < Math.max(1, ring * 6); i++) {
      const a = (i / (ring * 6 || 1)) * Math.PI * 2,
        found = at(x + Math.cos(a) * ring * 0.25, z + Math.sin(a) * ring * 0.25);
      if (found && good(found)) return found;
    }
}

/** The look of a home on the first day. */
export function firstLook(plan: HomePlan): HomeLook {
  return {
    rooms: plan.rooms.map((r) => ({ room: r.id, ...r.look })),
    kitchen: kitchens[plan.id] ?? [0, 0],
    pieces: (furniture[plan.id] ?? []).map(([kind, x, z, turn, tint, tone], i) => {
      const [a, b] = (kinds[kind] as Kind).first ?? [0, 0];
      return { id: i + 1, kind, x, z, turn, tint: tint ?? a, tone: tone ?? b };
    }),
  };
}

const pick = (v: number, choices: Swatch[]) => (Number.isInteger(v) && v >= 0 && v < choices.length ? v : 0);
/** A saved look that is safe to draw. A piece that this version does not know, or that no longer fits, is left out. */
export function tidy(plan: HomePlan, saved: HomeLook | null): HomeLook {
  const first = firstLook(plan);
  if (!saved) return first;
  const pieces: Piece[] = [],
    has = (kind: string) => pieces.some((p) => p.kind === kind);
  // What has to be there finds its place first.
  for (const p of first.pieces.filter((p) => kindOf(p.kind)!.fixed)) {
    const own = saved.pieces.find((o) => o.kind === p.kind);
    pieces.push(own && fits(plan, own, []) ? { ...own, tint: pick(own.tint, cloths), tone: pick(own.tone, tones) } : { ...p, id: own?.id ?? nextId(saved.pieces) });
  }
  for (const p of saved.pieces) {
    const kind = kindOf(p.kind);
    if (!kind || (kind.fixed && (kind.only !== (plan.office ? "office" : "home") || has(p.kind)))) continue;
    const piece = { ...p, id: pieces.some((o) => o.id === p.id) ? nextId([...saved.pieces, ...pieces]) : p.id, tint: pick(p.tint, cloths), tone: pick(p.tone, tones) };
    if (fits(plan, piece, pieces)) pieces.push(piece);
  }
  return {
    pieces,
    kitchen: [pick(saved.kitchen[0], cupboards), pick(saved.kitchen[1], worktops)],
    rooms: first.rooms.map((room) => {
      const own = saved.rooms.find((r) => r.room === room.room);
      if (!own) return room;
      return { room: room.room, paint: pick(own.paint, paints), floor: pick(own.floor, floors), feature: pick(own.feature, features), curtain: pick(own.curtain, curtains) };
    }),
  };
}

/** The look of one room in another, larger or smaller one. What finds no place there is left out. */
export function moveIn(from: HomePlan, to: HomePlan, look: HomeLook): HomeLook {
  const pieces: Piece[] = [],
    order = [...look.pieces].sort((a, b) => Number(!!kindOf(b.kind)?.fixed) - Number(!!kindOf(a.kind)?.fixed));
  for (const piece of order) {
    if (!kindOf(piece.kind)) continue;
    // As far from the walls, in proportion
    const x = (piece.x * to.half.x) / from.half.x,
      z = (piece.z * to.half.z) / from.half.z;
    const at = around(x, z, (x, z) => settle(to, piece, x, z), (next) => fits(to, next, pieces), 12);
    if (at) pieces.push(at);
  }
  return tidy(to, { ...look, pieces });
}

type Placed = [kind: KindId, x: number, z: number, turn: number, tint?: number, tone?: number];
const kitchens: Record<string, HomeLook["kitchen"]> = { club_flat: [0, 2], city_flat: [3, 0], terrace: [1, 2], detached: [2, 0], villa: [4, 1] };
const furniture: Record<string, Placed[]> = {
  club_flat: [
    ["rug", -1.35, -1.75, 0, 1],
    ["sofa", 0.42, -1.75, 6, 3],
    ["coffee_table", -1.2, -1.75, 2],
    ["tv", -4.18, -1.75, 2],
    ["armchair", -2.1, -0.05, 4, 8],
    ["floor_lamp", 0.6, -3.1, 0],
    ["tall_plant", -4.02, -3.05, 0],
    ["round_dining", -1.5, 2.2, 0],
    ["pendant", -1.5, 2.2, 0],
    ["painting", 0.87, -1.75, 6, 5, 0],
    ["bed", 3.3, -2.05, 6, 1, 0],
    ["bedside", 4.18, -0.9, 6],
    ["wardrobe", 1.38, -2.1, 2],
    ["tall_painting", 4.37, 0.22, 6, 6],
    ["trophy_cabinet", 3.5, 1.06, 0],
    ["framed_shirt", 3.3, 3.36, 4],
  ],
  city_flat: [
    ["rug", -0.45, -2.6, 2, 2],
    ["corner_sofa", -1.95, -2.6, 2, 1],
    ["round_table", -0.35, -2.6, 0],
    ["tv", 1.78, -2.6, 6, 0, 2],
    ["arc_lamp", -3.05, -2.9, 2],
    ["lounge_chair", -4.95, -2.35, 1],
    ["side_table", -5.2, -3.4, 0],
    ["tall_plant", -5.6, -0.4, 0],
    ["dining_table", -0.75, 2, 0],
    ["pendant", -1.15, 2, 0],
    ["pendant", -0.35, 2, 0],
    ["painting", 1.975, 0.75, 6, 3, 2],
    ["framed_shirt", -3.4, 4.165, 4],
    ["bed", 4.94, -2.2, 6, 3, 1],
    ["bedside", 5.79, -3.6, 6, 0, 1],
    ["bedside", 5.79, -0.85, 6, 0, 1],
    ["round_rug", 4, -2.2, 0, 1],
    ["wardrobe", 3.7, -0.01, 4, 0, 1],
    ["tall_painting", 2.165, -2.2, 2, 5],
    ["desk", 5.2, 3.5, 4, 2, 1],
    ["trophy_cabinet", 3.6, 0.66, 0],
    ["tactics_board", 3, 3.5, 3],
    ["floor_lamp", 4.8, 0.72, 0],
  ],
  terrace: [
    ["dining_table", -1.35, -4.3, 0, 4, 0],
    ["pendant", -1.35, -4.3, 0, 0, 4],
    ["tall_plant", -2.9, -5.6, 0],
    ["rug", -0.7, 0.45, 2, 5],
    ["fireplace", -0.65, 1.99, 4],
    ["sofa", 1.38, 0.95, 6, 4],
    ["armchair", -2.45, -0.6, 1, 8],
    ["coffee_table", -0.6, 0.6, 2],
    ["tv", -3.08, 1.15, 2],
    ["floor_lamp", 0.7, -1.5, 0, 10, 4],
    ["framed_shirt", 0.95, 2.165, 4],
    ["bed", -2.24, 4.2, 2, 5, 0],
    ["bedside", -3.09, 2.95, 2],
    ["bedside", -3.09, 5.45, 2],
    ["wardrobe", 0.6, 2.66, 0, 0, 0],
    ["round_rug", -0.7, 4.3, 0, 0],
    ["trophy_cabinet", 2.22, 1.4, 2, 0, 0],
    ["scarf", 3.28, 0.9, 6],
  ],
  detached: [
    ["rug", -2.95, -2.2, 0, 0],
    ["fireplace", -6.29, -2.1, 2],
    ["sofa", -2.95, -0.5, 4, 3],
    ["sofa", -2.95, -3.75, 0, 3],
    ["coffee_table", -2.95, -2.15, 0, 0, 1],
    ["armchair", -5, -0.75, 3, 5],
    ["tall_plant", -6.1, -4.4, 0],
    ["floor_lamp", -4.4, 0.2, 0],
    ["dining_table", 2.05, -2.6, 2, 0, 1],
    ["pendant", 2.05, -2.95, 0, 0, 4],
    ["pendant", 2.05, -2.2, 0, 0, 4],
    ["tv", 0.18, -0.45, 6, 0, 0],
    ["painting", 0.565, -0.7, 2, 6],
    ["bed", -5.44, 2.75, 2, 7, 0],
    ["bedside", -6.29, 1.4, 2],
    ["bedside", -6.29, 4.1, 2],
    ["wardrobe", -2.7, 4.49, 4, 0, 0],
    ["rug", -4.4, 2.75, 2, 10],
    ["framed_shirt", 0.95, 4.765, 4],
    ["trophy_cabinet", 5.0, 0.86, 0, 0, 1],
    ["desk", 5.8, 2.7, 6, 8, 1],
    ["table_football", 3.2, 3.6, 0],
    ["bookcase", 3.2, 0.81, 0, 0, 1],
    ["pitch_print", 1.69, 3.4, 2, 4],
    ["floor_lamp", 6.2, 4.4, 0],
  ],
  villa: [
    ["rug", -4.4, -2.6, 0, 1],
    ["fireplace", -8.29, -2.6, 2, 0, 2],
    ["corner_sofa", -4.4, -0.7, 4, 10],
    ["lounge_chair", -6.4, -4.3, 1, 8],
    ["lounge_chair", -2.5, -4.3, 7, 8],
    ["coffee_table", -4.6, -2.7, 0, 0, 2],
    ["arc_lamp", -2.3, -0.9, 5, 0, 4],
    ["tall_plant", -8.1, -5.2, 0, 0, 2],
    ["tall_plant", 1.2, -5.2, 0, 0, 2],
    ["dining_table", 0.1, -2.4, 2, 2, 1],
    ["pendant", 0.1, -2.75, 0, 0, 4],
    ["pendant", 0.1, -2.05, 0, 0, 4],
    ["painting", 1.575, -0.35, 6, 6, 2],
    ["bed", -7.44, 3.4, 2, 2, 1],
    ["bedside", -8.29, 2.05, 2, 0, 1],
    ["bedside", -8.29, 4.75, 2, 0, 1],
    ["wardrobe", -4, 5.29, 4, 0, 1],
    ["armchair", -3.9, 1.65, 6, 0],
    ["rug", -6.4, 3.4, 2, 0],
    ["pool_table", 4.6, 3.4, 0],
    ["spots", 4, 3.4, 0, 0, 2],
    ["spots", 5.2, 3.4, 0, 0, 2],
    ["trophy_cabinet", 7.4, 1.36, 0, 0, 2],
    ["trophy_cabinet", 5.7, 1.36, 0, 0, 2],
    ["match_ball", 8.1, 4.95, 0],
    ["framed_shirt", 1.9, 5.565, 4],
    ["scarf", 2.2, 1.16, 0],
    ["exercise_bike", 2.4, 1.8, 0],
    ["tv", 0.76, 4.5, 2, 0, 1],
    ["sideboard", -0.45, 5.38, 4, 0, 1],
  ],
  office_1: [
    ["office_desk", 0.85, 0, 6, 2, 0],
    ["whiteboard", -2.175, -0.72, 2],
    ["wall_tv", -2.17, 0.9, 2],
    ["trophy_cabinet", -0.1, 1.58, 4, 0, 0],
    ["filing_cabinet", 1.9, -1.5, 6],
    ["small_plant", -1.95, -1.55, 0],
    ["framed_shirt", 2.165, 0.5, 6],
    ["clock", 1.1, 1.775, 4],
  ],
  office_2: [
    ["office_desk", 1.15, 0, 6, 2, 0],
    ["whiteboard", -2.475, -0.85, 2],
    ["wall_tv", -2.47, 0.95, 2],
    ["trophy_cabinet", -0.1, 1.88, 4, 0, 0],
    ["bookcase", 2.33, 1.55, 6],
    ["filing_cabinet", 2.2, -1.75, 6],
    ["small_plant", -2.24, -1.84, 0],
    ["framed_shirt", 2.465, -0.3, 6],
    ["clock", 1.1, 2.075, 4],
  ],
  office_3: [
    ["office_desk", 1.05, 0, 6, 9, 1],
    ["rug", 1.05, 0, 0, 2],
    ["whiteboard", -2.875, -0.95, 2, 0, 2],
    ["wall_tv", -2.87, 1, 2],
    ["trophy_cabinet", -0.3, 2.18, 4, 0, 1],
    ["sideboard", 2.68, 0, 6, 0, 1],
    ["painting", 2.875, 0, 6, 4, 1],
    ["bookcase", 2.73, -1.75, 6, 0, 1],
    ["filing_cabinet", 2.6, 1.75, 6],
    ["framed_shirt", 1.3, 2.365, 4],
    ["tall_plant", -2.5, -2.02, 0],
  ],
  office_4: [
    ["office_desk", 1.6, 0, 6, 9, 1],
    ["rug", 1.6, 0, 0, 2],
    ["whiteboard", -3.575, -1.15, 2, 0, 2],
    ["wall_tv", -3.57, 1.05, 2],
    ["trophy_cabinet", -1.05, 2.58, 4, 0, 1],
    ["trophy_cabinet", 0.55, 2.58, 4, 0, 1],
    ["sideboard", 3.38, 0, 6, 0, 1],
    ["painting", 3.575, 0, 6, 4, 1],
    ["bookcase", 3.43, -1.75, 6, 0, 1],
    ["bookcase", 3.43, 1.75, 6, 0, 1],
    ["framed_shirt", 2.2, 2.765, 4],
    ["round_rug", -2, -1.35, 0, 1],
    ["round_table", -2, -1.35, 0],
    ["lounge_chair", -2.95, -1.3, 2, 8],
    ["lounge_chair", -1.05, -1.3, 6, 8],
    ["tall_plant", -3.2, -2.4, 0],
  ],
  office_5: [
    ["office_desk", 2.1, 0, 6, 9, 1],
    ["rug", 2.1, 0, 0, 2],
    ["whiteboard", -4.275, -1.3, 2, 0, 2],
    ["wall_tv", -4.27, 1.2, 2],
    ["trophy_cabinet", -1.5, 2.98, 4, 0, 1],
    ["trophy_cabinet", 0.1, 2.98, 4, 0, 1],
    ["sideboard", 4.08, 0, 6, 0, 1],
    ["painting", 4.275, 0, 6, 4, 1],
    ["bookcase", 4.13, -1.9, 6, 0, 1],
    ["bookcase", 4.13, 1.9, 6, 0, 1],
    ["framed_shirt", 1.75, 3.165, 4],
    ["tall_painting", 2.9, 3.175, 4, 3, 1],
    ["rug", -2.2, -1.5, 0, 1],
    ["sofa", -2.2, -2.55, 0, 2, 1],
    ["coffee_table", -2.2, -1.45, 0, 0, 1],
    ["lounge_chair", -0.5, -1.5, 6, 8],
    ["tall_plant", -3.9, -2.8, 0, 0, 2],
    ["tall_plant", 3.9, -2.75, 0, 0, 2],
    ["match_ball", 1.1, 2.95, 4],
  ],
};
export const everyPlan = Object.values(plans);
