import type { HomeView, RoomLook } from "./types";

// Floor plans. Metres, with the middle of the home at the origin, x to the
// right and z towards the front, where the first camera stands. The large
// windows look to the back. Rooms are free space: walls lie between them.

export type Span = [from: number, to: number];
export type Side = "n" | "e" | "s" | "w";

export interface Room {
  id: string;
  name: string;
  x: Span;
  z: Span;
  /** The wall that takes a finish of its own. */
  feature: Side;
  look: Omit<RoomLook, "room">;
}

/** A hole in a wall. `door` is shut: it leads out of the home, or to a room that nobody sees. */
export interface Hole {
  kind: "gap" | "door" | "window" | "glass";
  /** Along the wall. */
  span: Span;
  low: number;
  high: number;
}
export interface Wall {
  /** The way it runs. */
  along: "x" | "z";
  /** Its middle on the other axis. */
  at: number;
  span: Span;
  thick: number;
  holes: Hole[];
  /** Set for the four walls around the home. */
  outer?: Side;
}
export interface Kitchen {
  /** Middle of the back of the row, which stands against a wall. */
  x: number;
  z: number;
  /** As in `Piece`. */
  turn: number;
  length: number;
  /** Middle and size. The long side runs along the row. */
  island?: { x: number; z: number; length: number; depth: number };
}
export interface HomePlan {
  id: string;
  /** Half the width and depth, and the height of the ceiling. */
  half: { x: number; z: number };
  height: number;
  rooms: Room[];
  walls: Wall[];
  /** An office has none. */
  kitchen?: Kitchen;
  /** 1 to 5, when this is the player's office at the club. */
  office?: number;
  /** Where somebody who comes in stands, and the way they look (0 is to the back, a quarter turn is to the left). */
  start: { x: number; z: number; yaw: number };
  /** What the windows show: the city from this many floors up, a garden, or the training pitch of the club. */
  outside: { floor: number } | "garden" | "pool" | "pitch";
}

const outerThick = 0.3,
  thin = 0.14;

const gap = (from: number, to: number, high = 2.15): Hole => ({ kind: "gap", span: [from, to], low: 0, high });
const door = (at: number): Hole => ({ kind: "door", span: [at - 0.45, at + 0.45], low: 0, high: 2.1 });
const pane = (from: number, to: number, low = 0.75, high = 2.2): Hole => ({ kind: "window", span: [from, to], low, high });
const glass = (from: number, to: number, high = 2.3): Hole => ({ kind: "glass", span: [from, to], low: 0, high });

const inner = (along: Wall["along"], at: number, from: number, to: number, ...holes: Hole[]): Wall => ({ along, at, span: [from, to], thick: thin, holes });

/** The four walls around a home. */
function around(x: number, z: number, holes: Partial<Record<Side, Hole[]>>): Wall[] {
  const t = outerThick,
    wall = (outer: Side, along: Wall["along"], at: number, reach: number): Wall => ({
      along,
      at,
      span: [-reach, reach],
      thick: t,
      holes: holes[outer] ?? [],
      outer,
    });
  return [
    wall("n", "x", -z - t / 2, x + t),
    wall("s", "x", z + t / 2, x + t),
    wall("w", "z", -x - t / 2, z),
    wall("e", "z", x + t / 2, z),
  ];
}

const room = (id: string, name: string, x: Span, z: Span, feature: Side, [paint, floor, finish, curtain]: number[]): Room => ({
  id,
  name,
  x,
  z,
  feature,
  look: { paint, floor, feature: finish, curtain },
});

const clubFlat: HomePlan = {
  id: "club_flat",
  half: { x: 4.4, z: 3.4 },
  height: 2.5,
  rooms: [
    room("living", "Living room", [-4.4, 0.9], [-3.4, 3.4], "e", [1, 0, 0, 1]),
    room("bedroom", "Bedroom", [1.04, 4.4], [-3.4, 0.7], "e", [4, 6, 0, 1]),
    room("hall", "Hall", [1.04, 4.4], [0.84, 3.4], "e", [0, 0, 0, 0]),
  ],
  walls: [
    ...around(4.4, 3.4, { n: [pane(-3.7, -0.3, 0.5), pane(1.75, 3.7)], w: [pane(-0.1, 1.1, 1.15)], s: [door(2.0)], e: [door(2.3)] }),
    inner("z", 0.97, -3.4, 3.4, gap(1.35, 2.35)),
    inner("x", 0.77, 1.04, 4.4, gap(1.3, 2.2)),
  ],
  kitchen: { x: -4.4, z: 1.65, turn: 2, length: 3.4 },
  start: { x: 0.35, z: 2.7, yaw: 0.5 },
  outside: { floor: 5 },
};

const cityFlat: HomePlan = {
  id: "city_flat",
  half: { x: 6, z: 4.2 },
  height: 2.75,
  rooms: [
    room("living", "Living room", [-6, 2], [-4.2, 4.2], "e", [0, 3, 2, 2]),
    room("bedroom", "Bedroom", [2.14, 6], [-4.2, 0.3], "e", [7, 6, 1, 3]),
    room("study", "Study", [2.14, 6], [0.44, 4.2], "e", [5, 3, 0, 0]),
  ],
  walls: [
    ...around(6, 4.2, {
      n: [glass(-5.5, 1.5, 2.45), pane(2.9, 5.3, 0.45, 2.45)],
      w: [glass(-3.7, -0.7, 2.45)],
      s: [door(0.9)],
      e: [door(1.2)],
    }),
    inner("z", 2.07, -4.2, 4.2, gap(-0.95, 0), gap(1.6, 2.8)),
    inner("x", 0.37, 2.14, 6),
  ],
  kitchen: { x: -6, z: 2.1, turn: 2, length: 4, island: { x: -3.75, z: 2.1, length: 2.4, depth: 0.9 } },
  start: { x: 1.2, z: 3.4, yaw: 0.62 },
  outside: { floor: 14 },
};

const terrace: HomePlan = {
  id: "terrace",
  half: { x: 3.3, z: 6 },
  height: 2.6,
  rooms: [
    room("kitchen", "Kitchen", [-3.3, 3.3], [-6, -1.9], "e", [0, 4, 0, 0]),
    room("living", "Living room", [-3.3, 1.86], [-1.76, 2.2], "s", [6, 0, 1, 1]),
    room("bedroom", "Bedroom", [-3.3, 1.86], [2.34, 6], "w", [3, 6, 0, 1]),
    room("hall", "Hall", [2, 3.3], [-1.76, 6], "e", [0, 5, 1, 0]),
  ],
  walls: [
    ...around(3.3, 6, { n: [glass(-2.6, 1.2)], w: [pane(-1.5, -0.1)], s: [pane(-2.2, 0.7), door(2.65)], e: [door(3.9)] }),
    inner("x", -1.83, -3.3, 3.3, gap(-2.3, -0.9), gap(2.2, 3.1)),
    inner("x", 2.27, -3.3, 1.86),
    inner("z", 1.93, -1.76, 6, gap(-1.2, -0.2), gap(4.7, 5.6)),
  ],
  kitchen: { x: 3.3, z: -4.05, turn: 6, length: 3.7 },
  start: { x: -1.6, z: -1.2, yaw: 0 },
  outside: "garden",
};

const detached: HomePlan = {
  id: "detached",
  half: { x: 6.5, z: 4.8 },
  height: 2.7,
  rooms: [
    room("living", "Living room", [-6.5, 0.4], [-4.8, 0.5], "w", [1, 1, 3, 1]),
    room("kitchen", "Kitchen", [0.54, 6.5], [-4.8, 0.5], "e", [0, 4, 0, 0]),
    room("bedroom", "Bedroom", [-6.5, -1.67], [0.64, 4.8], "w", [8, 6, 1, 2]),
    room("hall", "Hall", [-1.53, 1.53], [0.64, 4.8], "e", [0, 1, 0, 0]),
    room("study", "Study", [1.67, 6.5], [0.64, 4.8], "e", [5, 1, 1, 0]),
  ],
  walls: [
    ...around(6.5, 4.8, {
      n: [glass(-5.3, -0.7), pane(1.5, 4.7, 1, 2.3)],
      w: [pane(1.7, 3.7)],
      s: [pane(-5.2, -3), door(0), pane(3, 5.2)],
      e: [pane(1.7, 3.7)],
    }),
    inner("z", 0.47, -4.8, 0.5, gap(-3.3, -1.5, 2.3)),
    inner("x", 0.57, -6.5, 6.5, gap(-1.2, -0.1)),
    inner("z", -1.6, 0.64, 4.8, gap(1.5, 2.4)),
    inner("z", 1.6, 0.64, 4.8, gap(1.5, 2.4)),
  ],
  kitchen: { x: 6.5, z: -2.3, turn: 6, length: 4.4, island: { x: 4.4, z: -2.3, length: 2.2, depth: 0.9 } },
  start: { x: -0.65, z: 0.1, yaw: 0.62 },
  outside: "garden",
};

const villa: HomePlan = {
  id: "villa",
  half: { x: 8.5, z: 5.6 },
  height: 3.2,
  rooms: [
    room("living", "Living room", [-8.5, 1.6], [-5.6, 1], "w", [0, 5, 2, 2]),
    room("kitchen", "Kitchen", [1.74, 8.5], [-5.6, 1], "e", [0, 5, 0, 0]),
    room("bedroom", "Bedroom", [-8.5, -3], [1.14, 5.6], "w", [2, 7, 1, 3]),
    room("hall", "Hall", [-2.86, 0.4], [1.14, 5.6], "e", [0, 5, 0, 0]),
    room("games", "Games room", [0.54, 8.5], [1.14, 5.6], "e", [9, 1, 1, 4]),
  ],
  walls: [
    ...around(8.5, 5.6, {
      n: [glass(-7.8, 1, 2.85), glass(2.4, 6.6, 2.85)],
      w: [pane(2.2, 4.6, 0.45, 2.6)],
      s: [door(-2.1), pane(2.6, 6.4, 0.9, 2.6)],
      e: [pane(2.4, 4.4, 0.9, 2.6)],
    }),
    inner("z", 1.67, -5.6, 1, gap(-3.6, -1.2, 2.6)),
    inner("x", 1.07, -8.5, 8.5, gap(-2.1, -0.4, 2.6)),
    inner("z", -2.93, 1.14, 5.6, gap(2, 3)),
    inner("z", 0.47, 1.14, 5.6, gap(2, 3.2)),
  ],
  kitchen: { x: 8.5, z: -2.4, turn: 6, length: 5.6, island: { x: 6.1, z: -2.6, length: 3, depth: 1.05 } },
  start: { x: -1.2, z: 0.5, yaw: 0.75 },
  outside: "pool",
};

/** The player's office. The desk stands towards the right, and whoever sits there has the window to the right hand. */
const office = (level: number, x: number, z: number, height: number, window: Hole, look: number[]): HomePlan => ({
  id: `office_${level}`,
  office: level,
  half: { x, z },
  height,
  rooms: [room("office", "Office", [-x, x], [-z, z], "w", look)],
  walls: around(x, z, { n: [window], s: [door(0.75 - x)] }),
  start: { x: 0.75 - x, z: z - 0.5, yaw: -0.9 },
  outside: "pitch",
});
/** One for each level of the club's office, and more room in each. */
export const offices = [
  office(1, 2.2, 1.8, 2.5, pane(-1.5, 0.7, 0.85, 2.15), [0, 7, 0, 0]),
  office(2, 2.5, 2.1, 2.55, pane(-1.8, 1.2, 0.75, 2.2), [2, 7, 1, 1]),
  office(3, 2.9, 2.4, 2.7, pane(-2.3, 1.9, 0.45, 2.4), [0, 1, 2, 0]),
  office(4, 3.6, 2.8, 2.85, glass(-3.1, 2.9, 2.55), [2, 1, 2, 2]),
  office(5, 4.3, 3.2, 3.1, glass(-3.8, 3.7, 2.8), [0, 3, 2, 2]),
];
export const officeOf = (level: number): HomePlan => offices[Math.min(5, Math.max(1, level)) - 1];

export const plans = { club_flat: clubFlat, city_flat: cityFlat, terrace, detached, villa };
export type PlanId = keyof typeof plans;
export const planOf = ({ kind, office }: Pick<HomeView, "kind" | "office">): HomePlan => (office ? officeOf(office) : plans[kind ?? "club_flat"]);

/** Part of a wall as one room sees it. */
export interface Stretch {
  room: Room;
  side: Side;
  wall: Wall;
  /** Its place on the other axis. */
  face: number;
  span: Span;
  holes: Hole[];
}
/** The turn of a piece with its back to this side of a room. */
export const facing: Record<Side, number> = { n: 0, w: 2, s: 4, e: 6 };
export const yawOf = (turn: number) => (turn * Math.PI) / 4;

/** All walls of all rooms, seen from inside. */
export function stretches({ rooms, walls }: HomePlan): Stretch[] {
  return rooms.flatMap((room) =>
    (["n", "e", "s", "w"] as Side[]).flatMap((side) => {
      const along = side === "n" || side === "s" ? "x" : "z",
        face = side === "n" ? room.z[0] : side === "s" ? room.z[1] : side === "w" ? room.x[0] : room.x[1],
        away = side === "n" || side === "w" ? -1 : 1;
      return walls.flatMap((wall) => {
        const span: Span = [Math.max(room[along][0], wall.span[0]), Math.min(room[along][1], wall.span[1])];
        if (wall.along !== along || Math.abs(wall.at - (away * wall.thick) / 2 - face) > 0.011 || span[1] - span[0] < 0.05) return [];
        const holes = wall.holes.filter((h) => h.span[0] < span[1] && h.span[1] > span[0]);
        return [{ room, side, wall, face, span, holes }];
      });
    }),
  );
}

/** A rectangle that may be turned. Half its width lies along (cos yaw, -sin yaw). */
export interface Box {
  x: number;
  z: number;
  width: number;
  depth: number;
  yaw: number;
}
const box = (x: Span, z: Span): Box => ({ x: (x[0] + x[1]) / 2, z: (z[0] + z[1]) / 2, width: x[1] - x[0], depth: z[1] - z[0], yaw: 0 });

/** Whether two rectangles share more than a sliver. */
export function overlap(a: Box, b: Box) {
  const slack = 0.015;
  for (const { yaw } of [a, b])
    for (const [ax, az] of [
      [Math.cos(yaw), -Math.sin(yaw)],
      [Math.sin(yaw), Math.cos(yaw)],
    ]) {
      const reach = ({ width, depth, yaw }: Box) =>
        (width / 2) * Math.abs(ax * Math.cos(yaw) - az * Math.sin(yaw)) + (depth / 2) * Math.abs(ax * Math.sin(yaw) + az * Math.cos(yaw));
      if (Math.abs((a.x - b.x) * ax + (a.z - b.z) * az) >= reach(a) + reach(b) - slack) return false;
    }
  return true;
}
/** Whether `a` lies inside the walls around the home. */
export function inside({ half }: HomePlan, { x, z, width, depth, yaw }: Box) {
  const [c, s] = [Math.abs(Math.cos(yaw)), Math.abs(Math.sin(yaw))],
    slack = 0.015;
  return Math.abs(x) + (width * c + depth * s) / 2 <= half.x + slack && Math.abs(z) + (width * s + depth * c) / 2 <= half.z + slack;
}

/** Depth of the cupboards against the wall. */
export const counter = 0.62;
/** The walls between the rooms, without their openings. */
export function between({ walls }: HomePlan): Box[] {
  const found: Box[] = [];
  for (const { along, at, span, thick, holes, outer } of walls) {
    if (outer) continue;
    let from = span[0];
    const part = (to: number) => {
      const across: Span = [at - thick / 2, at + thick / 2];
      if (to > from) found.push(along === "x" ? box([from, to], across) : box(across, [from, to]));
    };
    for (const hole of holes.filter((h) => h.kind === "gap").sort((a, b) => a.span[0] - b.span[0])) {
      part(hole.span[0]);
      from = hole.span[1];
    }
    part(span[1]);
  }
  return found;
}
/** What is built in: the walls between the rooms, and the kitchen. */
export function solids(plan: HomePlan): Box[] {
  const found = between(plan),
    k = plan.kitchen;
  if (!k) return found;
  const yaw = yawOf(k.turn);
  found.push({ x: k.x + (Math.sin(yaw) * counter) / 2, z: k.z + (Math.cos(yaw) * counter) / 2, width: k.length, depth: counter, yaw });
  if (k.island) found.push({ x: k.island.x, z: k.island.z, width: k.island.length, depth: k.island.depth, yaw });
  return found;
}

/** The floor that has to stay free in front of doors and openings, so that every room can be reached. */
export function ways({ walls }: HomePlan): Box[] {
  return walls.flatMap(({ along, at, thick, holes }) =>
    holes
      .filter((h) => h.kind === "gap" || h.kind === "door")
      .map((h) => {
        const reach = thick / 2 + 0.4,
          across: Span = [at - reach, at + reach];
        return along === "x" ? box(h.span, across) : box(across, h.span);
      }),
  );
}

export const roomAt = ({ rooms }: HomePlan, x: number, z: number) =>
  rooms.find((r) => x >= r.x[0] && x <= r.x[1] && z >= r.z[0] && z <= r.z[1]);
