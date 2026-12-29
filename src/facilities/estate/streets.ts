import * as T from "three";
import { randomStream } from "../../screens/career/live/three/surfaces";
import { Structure, asphalt, pale, warm } from "./architecture";
import type { Rect } from "./layout";
import { meadow } from "./grass";
import { traffic } from "./materials";
import type { Plan } from "./plan";
import { ways } from "./spread";
import { banner, beacon, bench, bikeStands, bin, bollard, lampPost, roadSign } from "./props";

// Roads around and through the estate. All lie on the axes, so what is road and
// what is pavement follows from a list of straight lines.

/** Top of the carriageway, of pavements, and of the paved ground in front of the stadium. */
const level = 0.045;
export const forecourt = 0.13;
const kerb = 0xa9a9a3,
  slabs = 0xa3a198;

interface Road {
  axis: "x" | "z";
  /** Place on the other axis, and both ends. */
  at: number;
  from: number;
  to: number;
  /** Half the width of the carriageway, and the width of both pavements. */
  half: number;
  walk: number;
  minor?: boolean;
}

export function roadsOf(plan: Plan): Road[] {
  const { side } = plan,
    { X, Z } = ways(plan.spread),
    home = plan.site === "home",
    along = home ? [-210, 0, 210] : [-210, 210];
  const roads: Road[] = [
    ...along.map((at): Road => ({ axis: "z", at: X(at), from: Z(-284.5), to: 284.5, half: 4.5, walk: 2 })),
    ...[-280, 280].map((at): Road => ({ axis: "x", at: Z(at), from: X(-214.5), to: X(214.5), half: 4.5, walk: 0 })),
    ...[-111, 115].map((at): Road => ({ axis: "x", at: Z(at), from: X(-321.5), to: X(321.5), half: 4.5, walk: 2 })),
    ...[-318, 318].map((at): Road => ({ axis: "z", at: X(at), from: Z(-111), to: 115, half: 3.5, walk: 0, minor: true })),
    ...[-200, -167, -129, 129, 166, 201].map(
      (at): Road => ({ axis: "x", at: Z(at), from: X(-210), to: X(210), half: 3.25, walk: 1.6, minor: true }),
    ),
  ];
  if (home) {
    const [from, to] = [0, side * 210].sort((a, b) => a - b);
    roads.push({ axis: "x", at: 53, from, to, half: 3.5, walk: 2, minor: true });
    roads.push({ axis: "z", at: side * 116, from: 53, to: 115, half: 4, walk: 0, minor: true });
  }
  return roads;
}

const within = (r: Road, v: number, margin = 0) => v > r.from - margin && v < r.to + margin;
/** The parts of a line from `from` to `to` that no road of `others` takes, `off` metres beside the axis of `road`. */
export function free(road: Road, others: Road[], off: number, margin = 0) {
  let parts: [number, number][] = [[road.from, road.to]];
  for (const o of others) {
    if (o.axis === road.axis || !within(o, road.at + off) || !within(road, o.at, o.half)) continue;
    const [a, b] = [o.at - o.half - margin, o.at + o.half + margin];
    parts = parts.flatMap(([from, to]): [number, number][] =>
      b <= from || a >= to
        ? [[from, to]]
        : ([
            [from, a],
            [b, to],
          ].filter(([f, t]) => t - f > 0.05) as [number, number][]),
    );
  }
  return parts;
}

const corner = 4;

/** Everything about roads that does not depend on where the plots are. */
export function streets(s: Structure, plan: Plan) {
  const { use } = s,
    roads = roadsOf(plan),
    luck = randomStream(plan.seed + 31);
  luck();
  /** A box of a road: `u` along it, `v` to its side. */
  const lay = (r: Road, u: number, v: number, y: number, length: number, height: number, width: number, colour: number) =>
    r.axis === "x" ? s.box(u, y, r.at + v, length, height, width, colour) : s.box(r.at + v, y, u, width, height, length, colour);
  const mark = (r: Road, u: number, v: number, length: number, width: number, colour: number, worn = 0.35) =>
    r.axis === "x"
      ? s.mark(u, level + 0.004, r.at + v, length, width, colour, worn)
      : s.mark(r.at + v, level + 0.004, u, width, length, colour, worn);
  const spot = (r: Road, u: number, v: number): [number, number] => (r.axis === "x" ? [u, r.at + v] : [r.at + v, u]);
  const crossed = zebras(plan);

  for (const r of roads) {
    const others = roads.filter((o) => o !== r);
    // Wheels leave their tracks between the junctions, not across them. A road that ends here makes a junction too.
    const met = others.map((o) => ({ ...o, from: o.from - r.half, to: o.to + r.half }));
    use("asphalt");
    const { wear } = s;
    s.wear = traffic;
    for (const [from, to] of free(r, met, 0)) lay(r, (from + to) / 2, 0, level - 0.1, to - from, 0.2, r.half * 2, asphalt);
    s.wear = wear;
    if (r.axis === "x")
      for (const o of met)
        // It reaches a little into its neighbours, or light shows through the seams.
        if (o.axis === "z" && within(r, o.at, o.half) && within(o, r.at))
          s.box(o.at, level - 0.1, r.at, o.half * 2 + 0.02, 0.2, r.half * 2 + 0.02, asphalt);
    if (r.walk)
      for (const e of [-1, 1]) {
        const edge = e * (r.half + r.walk / 2);
        for (const [from, to] of free(r, others, edge, corner)) {
          use("paving");
          lay(r, (from + to) / 2, e * (r.half + r.walk / 2 + 0.07), forecourt - 0.1, to - from, 0.2, r.walk - 0.14, slabs);
          // The kerb goes down where people cross.
          const gaps = crossed.filter((c) => c.road.axis === r.axis && c.road.at === r.at && c.u > from && c.u < to).map((c) => c.u);
          const ends = [from, ...gaps.flatMap((u) => [u - 1.6, u + 1.6]), to];
          use("concrete");
          for (let i = 0; i < ends.length; i += 2)
            lay(r, (ends[i] + ends[i + 1]) / 2, e * (r.half + 0.065), forecourt - 0.094, ends[i + 1] - ends[i], 0.2, 0.15, kerb);
          for (const u of gaps) {
            lay(r, u, e * (r.half + 0.065), level - 0.08, 3.2, 0.2, 0.15, kerb);
            use("paving");
            lay(r, u, e * (r.half + 0.8), forecourt - 0.05, 3.2, 0.11, 1.25, 0xa8977a);
            s.near(() => {
              use("concrete");
              for (let i = 0; i < 24; i++)
                for (let k = 0; k < 9; k++)
                  lay(r, u - 1.53 + i * 0.133, e * (r.half + 0.27 + k * 0.133), forecourt + 0.008, 0.028, 0.006, 0.028, 0xb29f80);
            });
            use("concrete");
          }
          s.near(() => {
            // Joints between the kerb stones, and a gully now and then.
            use("rubber");
            if (!r.minor || (r.at < 140 && r.at > ways(plan.spread).Z(-140)))
              for (let u = Math.ceil(from); u < to; u += 0.915)
                lay(r, u, e * (r.half - 0.008), forecourt - 0.04, 0.008, 0.085, 0.01, 0x55544f);
            for (let u = from + 8 + luck() * 6; u < to - 3; u += 27) {
              use("steel");
              lay(r, u, e * (r.half - 0.26), level + 0.004, 0.5, 0.012, 0.42, 0x2d2f31);
              for (let i = 0; i < 6; i++) lay(r, u - 0.2 + i * 0.08, e * (r.half - 0.26), level + 0.012, 0.022, 0.01, 0.36, 0x595d60);
            }
          });
        }
      }
    // Rounded corners: asphalt reaches out below a bend of pavement, but not to the grass inside it.
    if (r.axis === "x")
      for (const o of others) {
        if (o.axis !== "z" || !r.walk || !o.walk || !within(r, o.at, 0.1) || !within(o, r.at, 0.1)) continue;
        for (const ex of [-1, 1])
          for (const ez of [-1, 1]) {
            const px = o.at + ex * o.half,
              pz = r.at + ez * r.half,
              reach = corner - 0.1;
            if (!within(r, px + ex * 6) || !within(o, pz + ez * 6)) continue;
            use("asphalt");
            for (const [w, d] of [
              [o.walk, reach],
              [reach, r.walk],
              [o.walk + 0.5, r.walk + 0.5],
            ])
              s.box(px + (ex * w) / 2, level - 0.1, pz + (ez * d) / 2, w, 0.2, d, asphalt);
            bend(s, px + ex * corner, pz + ez * corner, ex, ez, [o.walk, r.walk]);
          }
      }
    surface(r, others);
  }

  function surface(r: Road, others: Road[]) {
    const lines = free(r, others, 0, 3.5);
    for (const [from, to] of lines) {
      if (to - from < 6) continue;
      const clear = (u: number) => !crossed.some((c) => c.road.axis === r.axis && c.road.at === r.at && Math.abs(c.u - u) < 5);
      if (!r.minor || r.at === 53) for (let u = from + 2; u < to - 2; u += 6) if (clear(u)) mark(r, u, 0, 3, 0.11, pale, 0.45);
      if (r.at === 53)
        for (const e of [-1, 1]) for (const k of [0.28, 0.46]) mark(r, (from + to) / 2, e * (r.half - k), to - from, 0.06, 0xd9b23a, 0.5);
      for (let u = from + 5 + luck() * 20; u < to - 5; u += 24 + luck() * 30) {
        const v = (luck() - 0.5) * r.half,
          [x, z] = spot(r, u, v);
        if (luck() < 0.5) {
          const [w, d] = spot({ ...r, at: 0 }, 1.5 + luck() * 6, 0.9 + luck() * 0.7);
          s.patch(x, level + 0.003, z, Math.abs(w), Math.abs(d), luck() < 0.5 ? 0x434341 : 0x6a6a67);
        }
        s.near(() => {
          use("steel");
          s.pipe([x, level - 0.02, z], [x, level + 0.008, z], 0.36, 0x4d5154);
          s.pipe([x, level - 0.02, z], [x, level + 0.011, z], 0.3, 0x3d4144);
          for (let i = -2; i <= 2; i++)
            for (let k = -2; k <= 2; k++)
              if (i * i + k * k < 6) s.box(x + i * 0.1, level + 0.012, z + k * 0.1, 0.05, 0.006, 0.05, 0x565b5e);
        });
      }
      // Give way where a minor road meets a bigger one.
      if (r.minor)
        for (const [end, way] of [
          [from, 1],
          [to, -1],
        ]) {
          if (!others.some((o) => o.axis !== r.axis && !o.minor && Math.abs(Math.abs(o.at - end) - o.half - 3.5) < 0.2)) continue;
          for (const row of [0, 0.32])
            for (let v = 0.35; v < r.half - 0.2; v += 0.9) mark(r, end + way * (row - 2.4), way * v, 0.2, 0.6, pale, 0.35);
        }
    }
  }

  for (const { road, u } of crossed) {
    // Stripes lie along the traffic. Zigzag lines and beacons tell drivers.
    for (let v = -road.half + 0.35; v < road.half; v += 1.1) mark(road, u, v + 0.05, 2.8, 0.56, 0xe9e8e2, 0.28);
    for (const e of [-1, 1]) {
      for (let k = 0; k < 4; k++) mark(road, u + e * (3.2 + k * 2.1), 0, 1.9, 0.1, pale, 0.4);
      mark(road, u + e * 1.9, 0, 0.12, road.half * 2 - 0.4, pale, 0.4);
      const [x, z] = spot(road, u + e * 1.9, e * (road.half + 0.45));
      beacon(s, x, forecourt, z);
    }
  }
  for (const r of roads.filter((r) => r.minor && r.walk && r.at !== 53))
    for (const e of [-1, 1]) {
      const [x, z] = spot(r, ways(plan.spread).X(e * 210) - e * 6.2, e * (r.half + 0.5));
      roadSign(s, x, forecourt, z, (e * Math.PI) / 2, "give-way");
    }
}

/** Where people cross the bigger roads. */
function zebras(plan: Plan) {
  const roads = roadsOf(plan);
  if (plan.site !== "home") return roads.filter((r) => r.axis === "x" && r.at === 115).map((road) => ({ road, u: 0 }));
  const boulevard = roads.find((r) => r.axis === "z" && r.at === 0)!;
  return [104, 62, ways(plan.spread).Z(-111) + 13].map((u) => ({ road: boulevard, u }));
}

/** The pavement around the corner of a junction, with its kerb. The middle of the curve is (x, z), and the grass is as far inside as `walks`. */
function bend(s: Structure, x: number, z: number, ex: number, ez: number, walks: [number, number]) {
  const n = 9,
    turn = ex * ez,
    /** A quarter of an ellipse that looks back at the junction. */
    curve = (width: number, depth: number) =>
      Array.from({ length: n + 1 }, (_, i): [number, number] => {
        const a = (i / n) * (Math.PI / 2);
        return [x - ex * Math.cos(a) * width, z - ez * Math.sin(a) * depth];
      }),
    inner = curve(corner - walks[0], corner - walks[1]),
    points = [...curve(corner, corner), ...inner],
    index = Array.from({ length: n }, (_, i) => {
      const [a, b, c, d] = [i, i + 1, i + n + 1, i + n + 2];
      return turn > 0 ? [c, b, a, c, d, b] : [c, a, b, c, b, d];
    });
  const slab = new T.BufferGeometry();
  slab.setAttribute(
    "position",
    new T.Float32BufferAttribute(
      points.flatMap(([px, pz]) => [px, forecourt, pz]),
      3,
    ),
  );
  slab.setAttribute(
    "uv",
    new T.Float32BufferAttribute(
      points.flatMap(([px, pz]) => [px, -pz]),
      2,
    ),
  );
  slab.setIndex(index.flat());
  slab.computeVertexNormals();
  s.shape(slab, "paving", slabs, 0.2);
  /** Stones along a curve. */
  const border = (line: [number, number][], y: number, width: number, colour: number) =>
    line.slice(1).forEach(([bx, bz], i) => {
      const [ax, az] = line[i];
      s.box(
        (ax + bx) / 2,
        y,
        (az + bz) / 2,
        Math.hypot(bx - ax, bz - az) + 0.036,
        0.2,
        width,
        colour,
        Math.atan2(turn * (bz - az), turn * (ax - bx)),
      );
    });
  s.use("paving");
  border(inner, forecourt - 0.104, 0.1, slabs);
  s.use("concrete");
  border(curve(corner - 0.02, corner - 0.02), forecourt - 0.094, 0.15, kerb);
}

/** Lamps with banners along the inner road of the home site. */
export const bannersOf = ({ side, site }: Plan) =>
  site === "home" ? Array.from({ length: 10 }, (_, i) => ({ x: (11 + i * 20) * side, z: 47 })) : [];

/** The paths from the doors of the buildings beside the car park to the next pavement. */
export const pathsOf = ({ lots, side, site }: Plan): Rect[] =>
  lots.flatMap((p) => {
    if (site !== "home" || p.turn || p.x * side < 0 || (p.z !== 23 && p.z !== 83) || p.row.kind === "team_bus") return [];
    const start = p.z + p.depth / 2,
      end = p.z === 23 ? 47.5 : 108;
    return [{ x: p.x, z: (start + end) / 2, width: 4, depth: end - start }];
  });

type Taken = (rect: Rect) => boolean;

/** Forecourt, inner road, car park and what stands there, for the home site. `taken` says where something else is. */
export function precinct(s: Structure, plan: Plan, taken: Taken) {
  const { box: b, use } = s,
    { side } = plan,
    wide = plan.spread.x,
    // A sunk pitch leaves a hole behind the front stand. The stadium brings the paving around it.
    from = plan.pitch.y ? 46 : -30;
  s.noShadow(() => {
    use("paving");
    // It reaches just under the pavement of the boulevard, or the ground shows through the seam.
    b(-side * (102.23 + wide / 2), forecourt - 0.1, (from + 102) / 2, 191.54 + wide, 0.2, 102 - from, 0xa9a69b);
    if (!taken({ x: 104 * side, z: -2, width: 192, depth: 5 })) b(side * 104, 0.02, -2, 192, 0.1, 5, slabs);
    for (const path of pathsOf(plan)) if (!taken(path)) b(path.x, 0.035, path.z, path.width, 0.13, path.depth, 0xb2aea3);
    use("asphalt");
    if (plan.lots.some((p) => p.row.kind === "team_bus" && p.x === 91 * side && p.z === 83))
      b(side * 91, level - 0.095, 83, 52, 0.2, 12, asphalt);
    // Car park, with its way in from the inner road.
    b(side * 39, level - 0.09, 83, 52, 0.2, 40, asphalt);
    b(side * 39, forecourt - 0.09, 59.8, 6.5, 0.2, 6.6, asphalt);
    use("concrete");
    for (const e of [-1, 1]) {
      b(side * 39 + e * 26.06, forecourt - 0.1, 83, 0.13, 0.2, 40.2, kerb);
      b(side * 39 + e * 14.65, forecourt - 0.1, 62.94, 22.8, 0.2, 0.13, kerb);
      b(side * 39 + e * 3.32, forecourt - 0.1, 60, 0.13, 0.22, 6, kerb);
    }
    b(side * 39, forecourt - 0.1, 103.06, 52.2, 0.2, 0.13, kerb);
    for (let i = 0; i <= 16; i++) {
      const x = (15 + i * 3) * side;
      for (const z of [67, 78, 88, 99]) {
        s.mark(x, level + 0.012, z, 0.1, 4.8, pale, 0.4);
        if (i === 16) continue;
        s.patch(x + 1.5 * side, level + 0.0105, z, 2.88, 4.8, asphalt, 0.25 + ((i * 7 + z * 3) % 11) * 0.075);
        // Wheel stops at the head of each bay.
        const head = z === 67 || z === 88 ? -2.15 : 2.15;
        use("rubber");
        b(x + 1.5 * side, level + 0.055, z + head * (z === 78 || z === 88 ? 1.06 : 1), 1.7, 0.1, 0.14, 0x2b2d2f);
        s.near(() => {
          use("paint");
          for (const e of [-1, 0, 1])
            b(x + (1.5 + e * 0.5) * side, level + 0.06, z + head * (z === 78 || z === 88 ? 1.06 : 1), 0.16, 0.1, 0.15, 0xd9b536);
        });
      }
    }
    // Arrows show the way round.
    for (const [x, z, way] of [
      [24, 72.5, 1],
      [52, 72.5, 1],
      [24, 93.5, -1],
      [52, 93.5, -1],
    ]) {
      s.mark(side * x, level + 0.012, z, 1.9, 0.14, pale, 0.4);
      for (const e of [-1, 1]) s.mark(side * x + way * 0.75, level + 0.012, z + e * 0.27, 0.85, 0.14, pale, 0.4, way * e * 0.7);
    }
  });
  const wear = s.wear;
  s.wear = 0;
  roadSign(s, side * 34.6, forecourt, 60, 0, "parking");
  for (const { x, z } of bannersOf(plan)) {
    lampPost(s, x, 0.05, z, 7.2, 0, 1);
    s.pool({ x, z: z + 1.7, height: 7.2, reach: 19, colour: warm, power: 0.9 });
    banner(s, x, 6.35, z, 1, 0.95, 2.6, [plan.primary, plan.secondary]);
  }
  // At the ends of the car park, and on the line between two bays.
  for (const [x, z] of [
    [12.4, 72.6],
    [12.4, 93.4],
    [39, 78],
    [39, 88],
    [65.6, 72.6],
    [65.6, 93.4],
  ]) {
    lampPost(s, side * x, level, z, 7.7, 0, 0);
    s.pool({ x: side * x, z, height: 7.7, reach: 21, colour: warm, power: 0.85 });
  }
  // Rest on the way to the gates.
  const seats = -side * 103;
  for (const e of [-1, 1]) {
    for (const x of [36, 45]) {
      const spot = { x: seats + e * x, z: 64.6, width: 3, depth: 2 };
      if (taken(spot)) continue;
      bench(s, spot.x, forecourt, spot.z, Math.PI);
      if (x === 45) bin(s, spot.x + e * 1.6, forecourt, spot.z);
    }
    for (let i = 0; i < 5; i++) bollard(s, -side * 7.4, forecourt, e * 8 + 48 + i * e * 1.6);
  }
  if (!taken({ x: -side * 20, z: 62.5, width: 8, depth: 3 })) bikeStands(s, -side * 20, forecourt, 62.5, 7);
  s.wear = wear;
}

/** Where the roads leave the estate: the place, the direction, and points along the lane that runs on from there. */
export function lanesOf(plan: Plan, trees: { x: number; z: number }[]) {
  const ends: [x: number, z: number, dx: number, dz: number][] = [],
    { X, Z } = ways(plan.spread);
  for (const e of [-1, 1]) {
    for (const z of [-111, 115]) ends.push([X(e * 321), Z(z), e, 0]);
    for (const x of plan.site === "home" ? [0] : [-210, 210]) ends.push([x, Z(e * 284), 0, e]);
  }
  const luck = randomStream(plan.seed + 61);
  luck();
  return ends.map(([x, z, dx, dz]) => {
    // Of a few winding lines the first that hits no tree.
    const lines = Array.from({ length: 12 }, () => {
      const bend = (luck() < 0.5 ? -1 : 1) * (14 + luck() * 34),
        turn = 62 + luck() * 30;
      const at = (u: number) => {
        const away = Math.min(1, u / 110) ** 2 * bend * Math.sin(u / turn);
        return new T.Vector2(x + dx * u + dz * away, z + dz * u + dx * away);
      };
      const points = Array.from({ length: 116 }, (_, i) => at(i * 5));
      return { points, hits: trees.filter((t) => points.some((p) => (p.x - t.x) ** 2 + (p.y - t.z) ** 2 < 30)).length };
    });
    return lines.reduce((best, line) => (line.hits < best.hits ? line : best)).points;
  });
}

/** Lanes run on over the hills, between hedges. `over` finds the ground at a place of the flat map. */
export function lanes(s: Structure, lines: T.Vector2[][], over: (x: number, z: number) => T.Vector3) {
  for (const points of lines) {
    const line = points.map((p, i) => {
      const way = points[Math.min(points.length - 1, i + 1)]
        .clone()
        .sub(points[Math.max(0, i - 1)])
        .normalize();
      return { p, nx: -way.y, nz: way.x };
    });
    /** A strip along the lane from step `first` on. `row` gives places beside the middle and heights over the ground. */
    const strip = (first: number, row: (i: number) => [side: number, y: number][]) => {
      const position: number[] = [],
        uv: number[] = [],
        index: number[] = [],
        m = row(first).length;
      line.slice(first).forEach(({ p, nx, nz }, k) => {
        row(first + k).forEach(([v, y], j) => {
          const g = over(p.x + nx * v, p.y + nz * v);
          position.push(g.x, g.y + y, g.z);
          uv.push(g.x, -g.z);
          if (!k || !j) return;
          const c = k * m + j;
          index.push(c - m - 1, c - 1, c, c - m - 1, c, c - m);
        });
      });
      const geometry = new T.BufferGeometry();
      geometry.setAttribute("position", new T.Float32BufferAttribute(position, 3));
      geometry.setAttribute("uv", new T.Float32BufferAttribute(uv, 2));
      // Rows from the right to the left look down: turn them over.
      geometry.setIndex(row(first)[0][0] < row(first)[m - 1][0] ? index.reverse() : index);
      geometry.computeVertexNormals();
      return geometry;
    };
    // The road of the estate narrows to a lane, which lies a little higher than the uneven ground.
    const half = (i: number) => T.MathUtils.lerp(4.5, 2.9, Math.min(1, i / 5)),
      lift = (i: number) => T.MathUtils.lerp(level - 0.01, 0.24, Math.min(1, i / 7));
    s.shape(
      strip(0, (i) =>
        [-half(i) - 0.5, -half(i), 0, half(i), half(i) + 0.5].map((v, k) => [
          v,
          k % 4 ? lift(i) + (k === 2 ? 0.04 * Math.min(1, i / 5) : 0) : -0.5,
        ]),
      ),
      "asphalt",
      0x5d6568,
      0,
    );
    const wild = (i: number, k: number) => Math.sin(i * 1.5 + k) * 0.5 + Math.sin(i * 0.6 + k * 2.3) * 0.5;
    for (const e of [-1, 1]) {
      s.shape(
        strip(2, (i) => [
          [e * (half(i) - 0.05), lift(i) - 0.06],
          [e * (half(i) + 1.3), lift(i) + 0.1],
          [e * (half(i) + 2.6), -0.1],
        ]),
        "lawn",
        meadow,
        0,
      );
      const up = (i: number, k: number) => (1.25 + 0.3 * wild(i, k)) * Math.min(1, (i - 4) / 2 + 0.15);
      s.shape(
        strip(4, (i) => [
          [e * (half(i) + 1.9), 0],
          [e * (half(i) + 1.95 + 0.15 * wild(i, 1)), up(i, 0) * 0.75],
          [e * (half(i) + 2.4), up(i, 0) + 0.15],
          [e * (half(i) + 3), up(i, 2)],
          [e * (half(i) + 3.45), 0],
        ]),
        "lawn",
        0x31471d,
        0,
      );
    }
  }
}

/** Whether somebody parked at this kerb: along the streets in front of the houses. */
export function kerbside(plan: Plan) {
  const luck = randomStream(plan.seed + 47),
    spots: { x: number; z: number; paint: number; e: number }[] = [],
    { Z } = ways(plan.spread);
  luck();
  for (const e of [-1, 1])
    for (let i = -26; i <= 26; i++) {
      const x = i * 7.5 + 3.6;
      const [here, paint] = [luck(), Math.floor(luck() * 6)];
      if (here < 0.38 && Math.abs(x) > 12 && Math.abs(x) < 196) spots.push({ x, z: Z(e * (129 + 2.25)), paint, e });
    }
  return spots;
}
