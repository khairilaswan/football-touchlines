import { randomStream } from "../../screens/career/live/three/surfaces";
import type { Chair } from "../../talk/press3d/guest";
import type { CanteenTable } from "../types";

// Where everything in the canteen stands, who sits on which chair, and the way
// from the counter to it. No drawing in here. Metres from the middle of the
// floor: the kitchen is at -z, the windows are at +x and the entrance is at +z.

/** From the middle to the walls, and height of the ceiling. */
export const ROOM = { w: 6.4, d: 5.6, h: 3.05 };
export const SEAT = 0.455;
/** Height of every table top. */
export const TOP = 0.74;
/** Behind the counter stand the cooks. The players walk along its front. */
export const COUNTER = { front: -3.85, back: -4.5, left: -4.3, right: 3.1, height: 0.92 };
/** Where the cooks stand, and the players whom they serve. */
export const COOKS = [-1.5, 1.35];
const SERVED = COUNTER.front + 0.5;

export const BIG = { width: 0.8, long: 1.86 },
  SMALL = { width: 0.72, long: 0.72 };
/** From the middle of a table to the pelvis of whoever sits at it. */
const REACH = 0.7;
const PITCH = 0.62;

interface Slot {
  x: number;
  z: number;
  small?: boolean;
}
const column = [-4.6, -1.53, 1.53, 4.6],
  row = { near: 2.05, far: -1.05 };
/** The fullest tables come to the front, where the camera sees them best. */
const SQUAD: Slot[] = [
  { x: column[1], z: row.near },
  { x: column[2], z: row.near },
  { x: column[0], z: row.near },
  { x: column[1], z: row.far },
  { x: column[2], z: row.far },
  { x: column[3], z: row.near },
];
const STAFF: Slot = { x: column[0], z: row.far };
/** By the windows, in sight of the door. */
const LONERS: Slot[] = [
  { x: 4.75, z: -0.6, small: true },
  { x: 4.75, z: -2.8, small: true },
  { x: 4.75, z: 4.62, small: true },
];

/** A table with its chairs. */
export interface Setting extends Slot {
  small: boolean;
  /** Its number in the list of the game. Undefined for a table that nobody uses today. */
  table?: number;
  /** One for each of its people, in the same order. */
  chairs: Chair[];
  /** Chairs that are free, pushed in. */
  free: Chair[];
  /** The one that is kept for the manager. */
  mine: Chair;
}

const { PI } = Math;
/** Both sides in turn, from the end where the manager sits down. So friends look at each other. */
const around = [0, 1, 2, 3, 4, 5].map((i) => ({ side: i % 2 ? 1 : -1, z: PITCH * (1 - Math.floor(i / 2)) }));
const pushed = 0.16;
const beside = ({ x, z }: Slot, { side, z: along }: (typeof around)[number], gap = 0): Chair => ({ x: x + side * (REACH - gap), z: z + along, floor: 0, seat: SEAT, yaw: (-side * PI) / 2 });

function lay(slot: Slot, people: number, table?: number): Setting {
  const { x, z, small = false } = slot,
    end = (yaw: number, gap: number): Chair => ({ x, z: z + Math.cos(yaw) * -((small ? SMALL.long : BIG.long) / 2 + 0.3 - gap), floor: 0, seat: SEAT, yaw });
  if (small) {
    // Back to the wall, or to the others.
    const own = z > 0 ? end(PI, 0) : end(0, 0);
    return { ...slot, small, table, chairs: people ? [own] : [], free: people ? [] : [end(PI, pushed)], mine: z > 0 ? end(0, table === undefined ? pushed : 0.04) : end(PI, 0.04) };
  }
  return {
    ...slot,
    small,
    table,
    chairs: around.slice(0, people).map((at) => beside(slot, at)),
    free: around.slice(people).map((at) => beside(slot, at, pushed)),
    mine: end(PI, 0.1),
  };
}

/** Everybody gets the chair that the game gave him. */
export function settings(tables: Pick<CanteenTable, "seats" | "staff" | "alone">[]): Setting[] {
  const list = tables.map((t, i) => ({ ...t, i })),
    squad = list.filter((t) => !t.staff && !t.alone).sort((a, b) => b.seats.length - a.seats.length || a.i - b.i),
    alone = list.filter((t) => t.alone && !t.staff),
    staff = list.find((t) => t.staff);
  return [
    ...SQUAD.map((slot, k) => lay(slot, squad[k]?.seats.length ?? 0, squad[k]?.i)),
    lay(STAFF, staff?.seats.length ?? 0, staff?.i),
    ...LONERS.slice(0, alone.length).map((slot, k) => lay(slot, 1, alone[k].i)),
  ];
}

export type Way = [x: number, z: number][];
/** Free lanes along the room, and across it. */
const lanes = [-3.07, 0, 3.07];

/** From a place at the counter to a chair at the far end of a table. He comes in from behind the table, so nobody has to get up. */
export function wayTo({ x, z }: Pick<Chair, "x" | "z">, from: number): Way {
  const last: Way = [
    [x, z - 0.78],
    [x, z - 0.02],
  ];
  if (z < 0) return [[from, SERVED], [(from * 2 + x) / 3, SERVED + 0.55], ...last];
  const lane = lanes.reduce((best, l) => (Math.abs(l - x) < Math.abs(best - x) ? l : best));
  return [[from, SERVED], [(from + lane) / 2, SERVED + 0.5], [lane, -2.3], [lane, -0.9], [lane + Math.sign(x - lane) * 0.16, 0.45], ...last];
}

/** Somebody who has only just got his food. */
export interface Late {
  setting: number;
  seat: number;
  /** Where he stands at the counter, and the second in which he leaves it. */
  from: number;
  leaves: number;
  way: Way;
}
/** A few who still stand at the counter when the picture opens. Only the chairs at the far ends of the tables can be reached. */
export function latecomers(all: Setting[], most: number, seed: number): Late[] {
  const luck = randomStream(seed);
  const ends = all
    .flatMap((s, setting) => (s.small || s.table === undefined ? [] : s.chairs.flatMap((c, seat) => (c.z < s.z - 0.1 ? [{ setting, seat, c, order: luck() }] : []))))
    .sort((a, b) => a.order - b.order);
  // One from each table, or a whole table would be empty.
  const picked = ends.filter((e, i) => ends.findIndex((o) => o.setting === e.setting) === i).slice(0, most);
  const places = [COOKS[0], COOKS[1], COOKS[0] - 0.95];
  return picked.map(({ setting, seat, c }, i) => ({ setting, seat, from: places[i], leaves: 2.5 + i * 7.5, way: wayTo(c, places[i]) }));
}
