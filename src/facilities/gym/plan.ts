import type { GroundPlayer, GroundSession, GroundTask, TrainingGroundView } from "../types";
import type { Exercise } from "../estate/drills";

// The gym without any 3D: how large it is at each level, what stands in it,
// and who works where. The middle of the floor is the origin. The racks stand
// along the back wall at -z, and somebody who looks in stands at +z.

export type Move = "squat" | "deadlift" | "bench" | "curl" | "press" | "goblet" | "bike" | "row" | "pulldown" | "stretch" | "table" | "rest" | "spot" | "treat" | "lead";
/** One place to work at. Whoever is there faces along `yaw`: 0 looks to +z. */
export interface Station {
  move: Move;
  x: number;
  z: number;
  yaw: number;
  stretch?: Exercise;
}
type Thing = "rack" | "platform" | "bench" | "dumbbells" | "bike" | "rower" | "tower" | "mat" | "table" | "tub" | "pool" | "turf" | "sled" | "boxes";
export interface Fixture {
  kind: Thing;
  x: number;
  z: number;
  yaw: number;
  /** Width and depth of what it takes up. */
  size: [number, number];
}

const sizes: Record<Thing, [width: number, depth: number]> = {
  rack: [1.4, 1.5],
  platform: [2.5, 1.5],
  bench: [1.3, 1.9],
  dumbbells: [2.3, 0.6],
  bike: [0.6, 1.25],
  rower: [0.6, 2.3],
  tower: [1.1, 1.5],
  mat: [0.75, 1.9],
  table: [0.75, 2],
  tub: [1, 1],
  pool: [0, 0],
  turf: [1.7, 0],
  sled: [0.75, 1.1],
  boxes: [1.5, 0.7],
};

interface Level {
  /** Half the width and depth, and the height, in metres. */
  w: number;
  d: number;
  h: number;
  racks: number;
  platforms: number;
  benches: number;
  bikes: number;
  rowers: number;
  towers: number;
  tables: number;
  tubs: number;
  /** Width and depth of the recovery pool. */
  pool?: [number, number];
}
const levels: Level[] = [
  { w: 5.8, d: 4.8, h: 2.9, racks: 1, platforms: 0, benches: 1, bikes: 3, rowers: 0, towers: 0, tables: 1, tubs: 0 },
  { w: 6.5, d: 5.3, h: 3.1, racks: 1, platforms: 1, benches: 1, bikes: 4, rowers: 1, towers: 1, tables: 1, tubs: 0 },
  { w: 7.4, d: 5.9, h: 3.4, racks: 2, platforms: 1, benches: 2, bikes: 5, rowers: 2, towers: 1, tables: 2, tubs: 2 },
  { w: 9.4, d: 6.5, h: 3.8, racks: 2, platforms: 2, benches: 2, bikes: 6, rowers: 2, towers: 1, tables: 2, tubs: 0, pool: [4.4, 2.6] },
  { w: 10, d: 7.1, h: 4.2, racks: 3, platforms: 1, benches: 3, bikes: 7, rowers: 3, towers: 2, tables: 2, tubs: 0, pool: [5.2, 3] },
];

export interface GymPlan {
  level: number;
  size: { w: number; d: number; h: number };
  fixtures: Fixture[];
  /** Places for those who train, the best mix first. */
  work: Station[];
  /** Places for light work apart from the others. */
  light: Station[];
  /** Places with the physio. */
  care: Station[];
  physios: Station[];
  coaches: Station[];
}

const { PI } = Math;
/** Takes one from each list in turn until all are empty. */
function mixed<A>(lists: A[][]): A[] {
  const all: A[] = [];
  for (let i = 0; lists.some((l) => i < l.length); i++) for (const list of lists) if (i < list.length) all.push(list[i]);
  return all;
}

export function gymPlan(level: number): GymPlan {
  const { w, d, h, racks, platforms, benches, bikes, rowers, towers, tables, tubs, pool } = levels[Math.min(5, Math.max(1, level)) - 1];
  const fixtures: Fixture[] = [];
  const put = (kind: Thing, x: number, z: number, yaw = 0, size = sizes[kind]) => fixtures.push({ kind, x, z, yaw, size });
  const many = <A>(n: number, make: (i: number) => A) => Array.from({ length: n }, (_, i) => make(i));

  // Along the back wall from left to right: racks, platforms, the dumbbells, and the water.
  const row = (i: number) => 1.75 - w + i * 2.62;
  const squats = many(racks, (i): Station => {
    put("rack", row(i), 0.95 - d);
    return { move: "squat", x: row(i), z: 1.2 - d, yaw: 0 };
  });
  const pulls = many(platforms, (i): Station => {
    put("platform", row(racks + i), 1.25 - d);
    return { move: "deadlift", x: row(racks + i), z: 1.1 - d, yaw: 0 };
  });
  const shelf = row(racks + platforms) - 0.1;
  put("dumbbells", shelf, 0.45 - d);
  const free: Station[] = [-0.95, 0.05, 1.05].map((x, i) => ({ move: (["curl", "goblet", "press"] as const)[i], x: shelf + x, z: 1.85 - d + 0.35 * (i % 2), yaw: 0.25 - 0.25 * i }));
  many(tubs, (i) => put("tub", w - 0.85 - i * 1.25, 0.8 - d));
  if (pool) put("pool", w - 0.15 - pool[0] / 2, 0.15 - d + pool[1] / 2, 0, pool);

  // Bikes along the left wall, and the rowers beside them.
  const ride = many(bikes, (i): Station => {
    const at = { x: 1.25 - w, z: 3.05 - d + i * 1.05, yaw: PI / 2 };
    put("bike", at.x, at.z, at.yaw);
    return { move: "bike", ...at };
  });
  const rowing = many(rowers, (i): Station => {
    const at = { x: 4.05 - w, z: d - 1 - i * 1.15, yaw: PI / 2 };
    put("rower", at.x, at.z, at.yaw);
    return { move: "row", ...at };
  });

  // Benches in the middle.
  const left = 4.3 - w,
    bench = (i: number) => left + i * 2.55,
    middle = 4.5 - d;
  const pushing = many(benches, (i): Station => {
    put("bench", bench(i), middle);
    return { move: "bench", x: bench(i), z: middle, yaw: 0 };
  });
  const spots = pushing.map(({ x, z }): Station => ({ move: "spot", x, z: z - 1.42, yaw: 0 }));

  // On the right, from the back to the front: the physio, the machines for the back, and the mats.
  const wet = pool ? pool[1] + 0.3 : tubs ? 1.6 : 0.2,
    couch = many(tables, (i) => ({ x: w - 0.85 - i * 2.05, z: wet + 1.5 - d }));
  const treated = couch.map(({ x, z }): Station => (put("table", x, z), { move: "table", x, z, yaw: 0 }));
  const physios = couch.map(({ x, z }): Station => ({ move: "treat", x: x - 0.7, z: z + 0.42, yaw: PI / 2 }));
  const from = wet + 3.3 - d,
    back = many(towers, (i): Station => {
      put("tower", w - 0.8, from + i * 1.75, PI / 2);
      return { move: "pulldown", x: w - 0.95, z: from + i * 1.75, yaw: PI / 2 };
    });
  const lines = Math.max(1, Math.floor((d - 0.15 - (from + (towers ? towers * 1.75 - 0.75 : -0.6))) / 2.05)),
    kinds: Exercise[] = ["lunge", "sit", "side", "straddle", "quad", "back", "toes"];
  const mats = many(lines * 4, (i): Station => {
    const at = { x: w - 0.75 - (i % 4) * 1.25, z: d - 1.15 - Math.floor(i / 4) * 2.05, yaw: PI };
    put("mat", at.x, at.z);
    return { move: "stretch", ...at, stretch: kinds[i % kinds.length] };
  });

  // A strip of turf down the middle of the better gyms, with a sled to push along it.
  if (level >= 3) {
    const far = d - 1,
      near = middle + 1.5;
    put("turf", 0.6, (far + near) / 2, 0, [sizes.turf[0], far - near]);
    put("sled", 0.6, near + 0.9);
    put("boxes", -1.3, near + 1.4, 0.25);
  }

  // Whoever waits for his turn stands beside the one who lifts.
  const beside = (s: Station, x: number, z: number): Station => ({ move: "rest", x: s.x + x, z: s.z + z, yaw: Math.atan2(-x, -z) });
  const waits = [...squats, ...pulls].map((s) => beside(s, 0.75, 1.55)).concat(pushing.map((s) => beside(s, 1.25, 0.25)), squats.map((s) => beside(s, -0.55, 1.7)), pushing.map((s) => beside(s, 0.35, 1.75)), rowing.map((s) => beside(s, 1.85, 0.1)));

  const coaches: Station[] = [
    { move: "lead", x: bench(0) - 1.35, z: middle - 0.6, yaw: 0.9 },
    { move: "lead", x: 2.75 - w, z: 3.2 - d + bikes * 0.62, yaw: -1.5 },
    { move: "lead", x: shelf + 0.9, z: 3.9 - d, yaw: -2.5 },
  ];
  const nearby = (a: Station, b: Station) => Math.hypot(a.x - b.x, a.z - b.z) < 0.85;
  const fixed = [...squats, ...pulls, ...free, ...ride, ...rowing, ...pushing, ...spots, ...treated, ...physios, ...back, ...mats, ...coaches];
  const open = waits.filter((s, i) => ![...fixed, ...waits.slice(0, i)].some((o) => nearby(s, o)) && !fixtures.some((f) => within(f, s, 0.2)));
  return {
    level,
    size: { w, d, h },
    fixtures,
    work: [...mixed([squats, ride, free, pushing, mats, pulls, rowing, back]), ...mixed([spots, open])],
    light: mixed([[...ride].reverse(), [...mats].reverse()]),
    care: [...treated, ...[...mats].reverse().map((s): Station => ({ ...s, stretch: "back" }))],
    physios,
    coaches,
  };
}

/** What you can walk over. */
export const flat: Thing[] = ["mat", "platform", "turf"];

/** Whether somebody at `s` stands in a fixture, or nearer than `gap` to it. */
export function within({ x, z, yaw, size: [width, depth] }: Fixture, s: Pick<Station, "x" | "z">, gap = 0) {
  const [c, n] = [Math.cos(yaw), Math.sin(yaw)],
    [dx, dz] = [s.x - x, s.z - z];
  return Math.abs(dx * c - dz * n) < width / 2 + gap && Math.abs(dx * n + dz * c) < depth / 2 + gap;
}

export interface Guest {
  /** Of the player, or minus that of a member of staff, less a thousand. */
  id: number;
  /** Nobody for the staff. */
  player?: GroundPlayer;
  look?: GroundPlayer["look"];
  task: GroundTask | "staff";
  station: Station;
}

const leads = ["coach", "assistant", "manager"];
/** Who is in the gym in this hour, and where. `day` changes who begins with what. */
export function cast(plan: GymPlan, ground: TrainingGroundView, session: Pick<GroundSession, "tasks" | "start">): Guest[] {
  const taken: Guest[] = [];
  const doing = (task: GroundTask) => ground.players.filter((_, i) => session.tasks[i][0] === task);
  const same = (a: Station, b: Station) => a.x === b.x && a.z === b.z;
  function seat(players: GroundPlayer[], task: GroundTask, places: Station[]) {
    for (const player of players) {
      const station = places.find((s) => !taken.some((t) => same(t.station, s)) && (s.move !== "spot" || taken.some((t) => t.station.move === "bench" && t.station.x === s.x)));
      // A large squad comes in two groups. The list names everybody.
      if (station) taken.push({ id: player.player.id, player, look: player.look, task, station });
    }
  }
  seat(doing("physio"), "physio", plan.care);
  seat(doing("recover"), "recover", plan.light);
  const turn = [...`${ground.date}${session.start}`].reduce((n, c) => (n * 31 + c.charCodeAt(0)) >>> 0, 7),
    fit = doing("train"),
    first = fit.length ? turn % fit.length : 0;
  seat([...fit.slice(first), ...fit.slice(0, first)], "train", plan.work);

  const staff = (stations: string[], places: Station[]) =>
    ground.staff
      .filter((s) => stations.includes(s.station))
      .slice(0, places.length)
      .forEach((s, i) => taken.push({ id: -1000 - s.id, look: s.look, task: "staff", station: places[i] }));
  const treated = taken.filter((t) => t.station.move === "table").length;
  if (treated) staff(["physio"], plan.physios.slice(0, treated));
  staff(leads, plan.coaches);
  return taken;
}

type Spot = Pick<Station, "x" | "z">;
/** How much stands in the way of an eye at `eye` that looks at `to`, without `but`. Of the way only the part before `share` counts. */
function blocked({ size: { w, d }, fixtures }: GymPlan, guests: Guest[], eye: Spot, to: Spot, share: number, but?: Station) {
  if (Math.abs(eye.x) > w - 0.3 || Math.abs(eye.z) > d - 0.3) return Infinity;
  const [dx, dz] = [to.x - eye.x, to.z - eye.z];
  let cost = 0;
  for (const { station: o } of guests) {
    if (o === but) continue;
    const t = Math.min(share, Math.max(0, ((o.x - eye.x) * dx + (o.z - eye.z) * dz) / (dx * dx + dz * dz)));
    cost += Math.max(0, 0.75 - Math.hypot(eye.x + dx * t - o.x, eye.z + dz * t - o.z)) * 2;
  }
  for (const f of fixtures) if (!flat.includes(f.kind) && within(f, eye, 0.1)) cost += 1;
  return cost;
}
/** The first of the best. */
function best<A>(all: A[], cost: (a: A, i: number) => number): A {
  const costs = all.map(cost);
  return all[costs.indexOf(Math.min(...costs))];
}

/** From where to look at somebody at work: in front, a little to the side, with as few others in between as can be. */
export function viewOf(plan: GymPlan, guests: Guest[], { station }: Guest): Spot {
  // Whoever lies on a bench or a table is seen from the side.
  const lies = station.move === "bench" || station.move === "table" || station.move === "pulldown" || station.move === "row",
    base = station.yaw + (lies ? PI / 2 : 0);
  const all = [2.5, 2].flatMap((far) =>
    [0.5, -0.5, 0.15, 0.9, -0.9, 1.4, -1.4, PI - 0.5, PI + 0.5].map((turn) => ({
      x: station.x + Math.sin(base + turn) * far,
      z: station.z + Math.cos(base + turn) * far,
      plain: Math.abs(turn) * 0.12 + (2.5 - far) * 0.2,
    })),
  );
  const { x, z } = best(all, (at) => at.plain + blocked(plan, guests, at, station, 1, station));
  return { x, z };
}

export interface Sight {
  name: string;
  at: [x: number, y: number, z: number];
  to: [x: number, y: number, z: number];
}
/** Places to look from, the whole room first. Nobody stands right before the eye, if that can be. */
export function sights(plan: GymPlan, guests: Guest[]): Sight[] {
  const { size: { w, d, h }, fixtures, light } = plan;
  const middle = (kinds: Thing[]): Spot => {
    const all = fixtures.filter((f) => kinds.includes(f.kind));
    return { x: all.reduce((n, f) => n + f.x, 0) / all.length, z: all.reduce((n, f) => n + f.z, 0) / all.length };
  };
  /** Looks at `to` from `far` away, as near to the direction `turn` as it can. */
  const from = (name: string, to: Spot, y: number, turn: number, far: number, up = 1.65): Sight => {
    const all = [0, 0.3, -0.3, 0.6, -0.6, 0.9, -0.9].flatMap((off) => [far, far * 0.8].map((r) => ({ x: to.x + Math.sin(turn + off) * r, z: to.z + Math.cos(turn + off) * r, plain: Math.abs(off) * 0.3 + (far - r) * 0.2 })));
    const { x, z } = best(all, (at) => at.plain + blocked(plan, guests, at, to, 0.6));
    return { name, at: [x, up, z], to: [to.x, y, to.z] };
  };
  const pool = fixtures.find((f) => f.kind === "pool"),
    tub = fixtures.find((f) => f.kind === "tub"),
    mats = light.find((s) => s.move === "stretch")!,
    weights = middle(["rack", "platform", "bench"]);
  const over = best([0.1, 0, 0.2, -0.1, 0.3, -0.2].flatMap((x) => [0.6, 0.75].map((z) => ({ x: x * w, z: z * d }))), (at, i) => i * 0.05 + blocked(plan, guests, at, { x: 0, z: -d * 0.45 }, 0.4));
  return [
    { name: "Whole gym", at: [over.x, Math.min(2.5, h - 0.6), over.z], to: [w * 0.05, 0.95, -d * 0.45] },
    from("Weights", { x: weights.x, z: weights.z - 0.6 }, 0.95, 0.35, 4.7),
    from("Bikes", middle(["bike"]), 0.85, 0.95, 3.8),
    from("Mats", { x: mats.x - 0.8, z: mats.z }, 0.5, -2.2, 4.2),
    from("Physio", middle(["table"]), 0.8, -0.8, 3.2),
    ...(pool ? [from("Recovery pool", pool, 0.8, -0.7, 4.5, 1.95)] : tub ? [from("Cold tubs", tub, 0.6, -0.7, 3.4, 1.95)] : []),
  ];
}
