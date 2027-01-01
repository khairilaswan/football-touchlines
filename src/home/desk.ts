import type { Point } from "../facilities/estate/architecture";
import { yawOf, type HomePlan } from "./plans";
import type { KindId } from "./looks";
import type { Piece } from "./types";

// Who sits where at the desk of the office, and which things in the room open
// a screen of the game. No drawing in here.

/** Along the depth of the desk piece: the manager at the back looks to +z, over the top, at the visitors. */
export const desk = { manager: -0.86, from: -0.5, to: 0.3, high: 0.74, visitors: 0.95, seat: 0.455 };
/** Two chairs always stand there, and a third comes for a third visitor. */
export const mostVisitors = 3;
export const chairsFor = (visitors: number) => (visitors > 2 ? [-0.66, 0, 0.66] : [-0.47, 0.47]);
/** Somebody who comes alone sits where the laptop does not hide them. */
export const seatsFor = (visitors: number) => (visitors === 1 ? [-0.47] : chairsFor(visitors).slice(0, visitors));

/** From the space of a piece to the room. */
export function placeOf({ x, z, turn }: Piece, [u, y, v]: Point): Point {
  const yaw = yawOf(turn),
    [s, c] = [Math.sin(yaw), Math.cos(yaw)];
  return [x + u * c + v * s, y, z - u * s + v * c];
}

/** The things on the desk and on the walls that open something. */
export type SpotId = "inbox" | "phone" | "diary" | "match" | "tactics" | "table" | "trophies" | "door";
export interface Spot {
  id: SpotId;
  at: Point;
  /** The piece that it belongs to. The door has none. */
  piece?: number;
}
/** Where the things lie on the desk. */
export const onDesk = {
  inbox: [0.44, 0, -0.06],
  phone: [-0.27, 0, -0.2],
  diary: [-0.7, 0, 0.02],
  match: [-0.02, 0, -0.27],
} satisfies Partial<Record<SpotId, Point>>;
const things: [SpotId, KindId, Point][] = [
  ["inbox", "office_desk", [onDesk.inbox[0], 0.98, onDesk.inbox[2]]],
  ["match", "office_desk", [onDesk.match[0], 0.76, onDesk.match[2] + 0.17]],
  ["phone", "office_desk", [onDesk.phone[0], 0.79, onDesk.phone[2]]],
  ["diary", "office_desk", [onDesk.diary[0], 0.9, onDesk.diary[2]]],
  ["tactics", "whiteboard", [0, 0.78, 0]],
  ["tactics", "tactics_board", [0, 1.3, 0]],
  ["table", "wall_tv", [0, 0.9, 0]],
  ["table", "tv", [0, 0.94, 0]],
  ["trophies", "trophy_cabinet", [0, 1.35, 0.2]],
];
export function spotsOf(plan: HomePlan, pieces: Piece[]): Spot[] {
  const found: Spot[] = [];
  for (const [id, kind, at] of things) {
    const piece = pieces.find((p) => p.kind === kind);
    if (piece && !found.some((s) => s.id === id)) found.push({ id, at: placeOf(piece, at), piece: piece.id });
  }
  const wall = plan.walls.find((w) => w.holes.some((h) => h.kind === "door")),
    way = wall?.holes.find((h) => h.kind === "door");
  if (wall && way) {
    const along = (way.span[0] + way.span[1]) / 2;
    found.push({ id: "door", at: wall.along === "x" ? [along, 1.4, wall.at] : [wall.at, 1.4, along] });
  }
  return found;
}

export interface Label {
  id: SpotId;
  /** Where the thing is in the picture, in pixels. Far outside when somebody looks another way. */
  x: number;
  y: number;
}
/**
 * Where the labels go: above their things, inside the picture, and never one on the other. What is out of sight
 * waits at the edge on its side.
 */
export function spread(labels: Label[], [width, height]: [number, number], [wide, tall]: [number, number], [top, bottom]: [number, number]) {
  const put: (Label & { away: boolean })[] = [],
    clamp = (v: number, low: number, high: number) => Math.max(low, Math.min(high, v));
  const [left, right, high, low] = [wide / 2 + 8, width - wide / 2 - 8, top + tall, height - bottom];
  for (const label of [...labels].sort((a, b) => a.y - b.y)) {
    const away = label.x < 0 || label.x > width,
      x = clamp(label.x, left, Math.max(left, right));
    let y = clamp(label.y, high, Math.max(high, low));
    const hit = (at: number) => put.find((o) => Math.abs(o.x - x) < wide + 6 && Math.abs(o.y - at) < tall + 4);
    // Down past those that are there already, and up again where the picture ends.
    for (let i = 0, o = hit(y); o && i < labels.length; i++, o = hit(y)) y = o.y + tall + 5;
    if (y > low) for (let i = 0, o = hit((y = low)); o && i < labels.length; i++, o = hit(y)) y = o.y - tall - 5;
    put.push({ id: label.id, x, y, away });
  }
  return put;
}

