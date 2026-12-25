import * as T from "three";
import { mergeGeometries } from "three/examples/jsm/utils/BufferGeometryUtils.js";
import { randomStream } from "../../screens/career/live/three/surfaces";
import { Structure, asphalt, flock, pale, shadowsOf, trim, type Point } from "./architecture";
import type { Surface } from "./layers";
import { coat, lacquer, type Palette } from "./materials";
import type { Club, Plot } from "./plan";

// Cars and the team bus. All shapes are generic. They drive towards +z, and
// stand on y = 0. Sheets of points describe the body, and every window, lamp
// and door line is a piece of the same sheet, moved out by a few millimetres.

const { clamp, lerp, smoothstep } = T.MathUtils;
const rubber = 0x17191b,
  black = 0x101214,
  chrome = 0xb9bfc3,
  tinted = 0x1b2429;

/** A sheet through rows of points. It faces the side from which rows go up while points go right. */
function sheet(rows: Point[][], flip = false) {
  const n = rows[0].length,
    index: number[] = [],
    uv: number[] = [];
  let up = 0;
  rows.forEach((row, j) => {
    let along = 0;
    if (j) up += Math.max(...row.map((p, i) => Math.hypot(...p.map((v, k) => v - rows[j - 1][i][k]))));
    row.forEach((p, i) => {
      if (i) along += Math.hypot(...p.map((v, k) => v - row[i - 1][k]));
      uv.push(along, up);
      if (!i || !j) return;
      const c = j * n + i,
        d = c - 1,
        b = c - n,
        a = b - 1;
      index.push(...(flip ? [a, c, b, a, d, c] : [a, b, c, a, c, d]));
    });
  });
  const geometry = new T.BufferGeometry();
  geometry.setAttribute("position", new T.Float32BufferAttribute(rows.flat(2), 3));
  geometry.setAttribute("uv", new T.Float32BufferAttribute(uv, 2));
  geometry.setIndex(index);
  geometry.computeVertexNormals();
  return geometry;
}

/** Numbers from `a` to `b` in `n` steps. */
const steps = (a: number, b: number, n: number) => Array.from({ length: n + 1 }, (_, i) => lerp(a, b, i / n));

const metres = (geometry: T.BufferGeometry, u: number, v: number) => {
  (geometry.attributes.uv as T.BufferAttribute).applyMatrix3(new T.Matrix3().makeScale(u, v));
  return geometry;
};
function block(x: number, y: number, z: number, w: number, h: number, d: number) {
  return metres(new T.BoxGeometry(w, h, d), Math.max(w, d), h).translate(x, y, z);
}

type Paint = T.ColorRepresentation | "body";
interface Part {
  geometry: T.BufferGeometry;
  surface: Surface;
  colour: Paint;
  wear?: number;
}

/** 0 for the other end of the site, 1 for the next rows of a car park, 2 for beside the car. */
type Detail = 0 | 1 | 2;
/** Cuts of a body: places near its ends, steps of a wheel arch, longest piece, share of the height, steps across. */
const grids = [
  { ends: [0, 0.12], arch: 3, gap: 2, levels: [0, 0.8, 1], across: 2 },
  { ends: [0, 0.04, 0.14, 0.34], arch: 6, gap: 1.1, levels: [0, 0.3, 0.7, 0.92, 1], across: 4 },
  {
    ends: [0, 0.012, 0.045, 0.1, 0.18, 0.3, 0.46],
    arch: 12,
    gap: 0.34,
    levels: [0, 0.1, 0.22, 0.4, 0.58, 0.72, 0.84, 0.92, 0.97, 1],
    across: 8,
  },
];

/** Tyre, rim and spokes on the side `e` of the axle. `x` is the outer face. */
function wheel(x: number, z: number, r: number, width: number, e: number, detail: Detail, spokes: number): Part[] {
  const place = (g: T.BufferGeometry) => g.rotateZ((-e * Math.PI) / 2).translate(x, r, z);
  const ring = (points: [number, number][], sides: number) =>
    new T.LatheGeometry(
      points.map(([radius, out]) => new T.Vector2(radius, out)),
      sides,
    );
  const disc = (radius: number, colour: number, surface: Surface) => ({
    geometry: place(new T.CircleGeometry(radius, 8).rotateX(-Math.PI / 2).translate(0, radius < r ? 0.012 : 0, 0)),
    ...{ surface, colour },
  });
  if (!detail) return [disc(r, rubber, "rubber"), disc(r * 0.64, 0x8d9397, "paint")];
  if (detail < 2)
    return [
      {
        geometry: place(metres(new T.CylinderGeometry(r, r, width, 14, 1, true), 2, 0.3).translate(0, -width / 2, 0)),
        surface: "rubber",
        colour: rubber,
      },
      { geometry: place(new T.RingGeometry(r * 0.64, r, 14).rotateX(-Math.PI / 2)), surface: "rubber", colour: rubber },
      { geometry: place(new T.CircleGeometry(r * 0.64, 14).rotateX(-Math.PI / 2)), surface: "paint", colour: 0x8d9397 },
    ];
  const parts: Part[] = [
    {
      geometry: place(
        ring(
          [
            [r * 0.9, -width],
            [r, -width * 0.86],
            [r, -width * 0.14],
            [r * 0.95, -0.006],
            [r * 0.86, 0.004],
            [r * 0.7, -0.004],
            [r * 0.68, -0.03],
          ],
          22,
        ),
      ),
      surface: "rubber",
      colour: rubber,
    },
    {
      geometry: place(
        ring(
          [
            [r * 0.7, -0.008],
            [r * 0.67, -0.004],
            [r * 0.64, -0.03],
            [r * 0.6, -0.1],
            [0.001, -0.1],
          ],
          20,
        ),
      ),
      surface: "paint",
      colour: 0x3b4044,
    },
  ];
  for (let i = 0; i < spokes; i++) {
    const spoke = new T.BoxGeometry(r * 0.56, 0.03, r * (spokes > 6 ? 0.1 : 0.17));
    spoke
      .translate(r * 0.38, 0, 0)
      .rotateZ(0.06)
      .rotateY((i * 2 * Math.PI) / spokes);
    parts.push({ geometry: place(spoke.translate(0, -0.035, 0)), surface: "steel", colour: 0xc3c8cb });
  }
  parts.push({
    geometry: place(new T.CylinderGeometry(r * 0.17, r * 0.2, 0.03, 12).translate(0, -0.012, 0)),
    surface: "steel",
    colour: 0x9fa5a9,
  });
  return parts;
}

interface Hull {
  length: number;
  width: number;
  /** Height of the body over the length, without the cabin. `e` is the distance to the nearer end. */
  top: (z: number) => number;
  /** How far the sides stand in at a height. */
  inset: (y: number, top: number) => number;
  /** Corner radii seen from above: across and along. */
  corner: [number, number];
  sill: number;
  axles: number[];
  /** Radius of the wheel arches. */
  arch: number;
  hub: number;
  crown: number;
  /** How far the middle of the front stands out. */
  bulge: number;
  rake: (y: number, z: number) => number;
}

/** The painted shell with open wheel arches, and a way to cut patches from its sides. */
function hull(h: Hull, detail: Detail) {
  const half = h.length / 2;
  const side = (y: number, z: number): Point => {
    const e = clamp(half - Math.abs(z), 0, h.corner[1]),
      round = h.corner[0] * (1 - Math.sqrt(1 - (1 - e / h.corner[1]) ** 2)),
      lean = h.rake(y, z);
    return [h.width / 2 - round - h.inset(y, h.top(z) - h.crown), y, z - lean];
  };
  const low = (z: number) => {
    let y = h.sill;
    for (const a of h.axles) if (Math.abs(z - a) < h.arch) y = Math.max(y, h.hub + Math.sqrt(h.arch ** 2 - (z - a) ** 2));
    return y;
  };
  const { ends, arch, gap: widest, levels, across } = grids[detail];
  const stations = new Set<number>();
  for (const e of ends) for (const k of [-1, 1]) stations.add(k * (half - e * (h.corner[1] / 0.46)));
  for (const a of h.axles) for (let i = 0; i <= arch; i++) stations.add(a - h.arch * Math.cos((i * Math.PI) / arch));
  const zs = [...stations].sort((a, b) => a - b);
  for (let i = zs.length - 1; i > 0; i--) {
    const gap = zs[i] - zs[i - 1],
      n = Math.floor(gap / widest);
    if (gap < 0.002) zs.splice(i, 1);
    else if (n) zs.splice(i, 0, ...steps(zs[i - 1], zs[i], n + 1).slice(1, -1));
  }
  const ring = (z: number) => {
    const from = low(z),
      to = h.top(z) - h.crown;
    return levels.map((k) => side(lerp(from, to, k), z));
  };
  const lid = (z: number, k: number): Point => {
    const [x, y, at] = side(h.top(z) - h.crown, z),
      end = Math.abs(z) > half - 0.001 ? Math.sign(z) * h.bulge * (1 - k * k) : 0;
    return [x * k, end ? y : y + h.crown * (1 - k * k), at + end];
  };
  const mirror = (row: Point[]) => row.map(([x, y, z]): Point => [-x, y, z]);
  const rows = zs.map(ring),
    lids = zs.map((z) => steps(1, -1, across).map((k) => lid(z, k)));
  const body = [sheet(rows), sheet(rows.map(mirror), true), sheet(lids)];
  /** A piece of the front (`e` = 1) or the back between two heights. `x` goes from -1 to 1 between the corners. */
  const cap = (e: number, y0: number, y1: number, x0 = -1, x1 = 1, out = 0) =>
    sheet(
      steps(y0, y1, detail === 2 && y1 - y0 < 0.02 ? 1 : across).map((y) => {
        const [x, , z] = side(y, e * half);
        return steps(x0, x1, across).map((k): Point => [x * k, y, z + e * (h.bulge * (1 - k * k) + out)]);
      }),
      e < 0,
    );
  for (const e of [-1, 1]) body.push(cap(e, low(e * half), h.top(e * half) - h.crown));
  return {
    body,
    cap,
    /** A piece of the side `e`, between two heights and two places along the car. The last two numbers slant its edges. */
    patch(e: number, y0: number, y1: number, z0: number, z1: number, out = 0.004, slant0 = 0, slant1 = 0) {
      const n = detail === 2 ? Math.max(1, Math.ceil(Math.abs(z1 - z0) / 0.12)) : 1,
        m = detail === 2 && y1 - y0 > 0.02 ? 5 : 1;
      const cut = steps(0, 1, n).map((k) =>
        steps(0, 1, m).map((t): Point => {
          const y = lerp(y0, y1, t),
            z = clamp(lerp(z0 + slant0 * t, z1 + slant1 * t, k), -half, half),
            [x, py, pz] = side(y, z);
          const near = (half - Math.abs(z)) / h.corner[1],
            ahead = near < 1 ? (1 - near) * Math.sign(z) : 0;
          return [e * (x + out), py, pz + out * ahead * 1.5];
        }),
      );
      return sheet(cut, e < 0);
    },
    side,
  };
}

interface Model {
  length: number;
  width: number;
  height: number;
  radius: number;
  axles: [rear: number, front: number];
  /** Height of the bonnet at its front and at the windscreen, and of the tail. */
  bonnet: [number, number];
  belt: number;
  tail: number;
  /** Along the car: foot of the windscreen, front and rear edge of the roof, foot of the rear window. */
  cabin: [number, number, number, number];
  /** Side windows as shares of the cabin side. */
  windows: [number, number][];
  spokes: number;
  cladding?: boolean;
}

const models = {
  hatchback: {
    ...{ length: 4.05, width: 1.78, height: 1.47, radius: 0.315, axles: [-1.24, 1.29], bonnet: [0.76, 0.98], belt: 0.95, tail: 0.98 },
    ...{
      cabin: [1.02, 0.28, -1.42, -1.84],
      windows: [
        [0.17, 0.5],
        [0.53, 0.83],
      ],
      spokes: 5,
    },
  },
  saloon: {
    ...{ length: 4.68, width: 1.83, height: 1.44, radius: 0.33, axles: [-1.4, 1.42], bonnet: [0.74, 0.96], belt: 0.94, tail: 1.02 },
    ...{
      cabin: [0.98, 0.2, -1.02, -1.72],
      windows: [
        [0.17, 0.47],
        [0.5, 0.8],
      ],
      spokes: 10,
    },
  },
  estate: {
    ...{ length: 4.7, width: 1.83, height: 1.48, radius: 0.33, axles: [-1.38, 1.43], bonnet: [0.75, 0.97], belt: 0.95, tail: 0.99 },
    ...{
      cabin: [1.0, 0.24, -1.85, -2.18],
      windows: [
        [0.15, 0.41],
        [0.435, 0.67],
        [0.695, 0.9],
      ],
      spokes: 7,
    },
  },
  suv: {
    ...{ length: 4.45, width: 1.87, height: 1.69, radius: 0.36, axles: [-1.31, 1.36], bonnet: [0.92, 1.12], belt: 1.09, tail: 1.1 },
    ...{
      cabin: [0.98, 0.34, -1.72, -2.04],
      windows: [
        [0.15, 0.43],
        [0.46, 0.72],
        [0.75, 0.89],
      ],
      spokes: 5,
      cladding: true,
    },
  },
  van: {
    ...{ length: 4.88, width: 1.92, height: 1.98, radius: 0.335, axles: [-1.48, 1.62], bonnet: [0.98, 1.2], belt: 1.17, tail: 1.18 },
    ...{ cabin: [1.62, 0.92, -2.26, -2.38], windows: [[0.1, 0.33]], spokes: 6 },
  },
} satisfies Record<string, Model>;
type Kind = keyof typeof models;

function carParts(m: Model, detail: Detail): Part[] {
  const half = m.length / 2,
    [foot, brow, end, rear] = m.cabin;
  const top = (z: number) => {
    const e = half - Math.abs(z);
    const [nose, cowl] = m.bonnet;
    const deck =
      z > foot
        ? lerp(cowl, nose, ((z - foot) / (half - foot)) ** 1.35)
        : z > rear
          ? lerp(m.belt, cowl, smoothstep(z, foot - 0.4, foot))
          : lerp(m.tail, m.belt, smoothstep(z, rear - 0.2, rear));
    return deck - 0.13 * (1 - clamp(e / 0.17, 0, 1)) ** 2;
  };
  // The nose leans back above the bumper and runs in below it. The tail does so a little less.
  const rake = (y: number, z: number) => {
    const share = (y - m.bonnet[0] * 0.62) / (m.bonnet[0] * 0.38),
      lean = 0.13 * clamp(share, 0, 1.3) ** 1.5 + 0.06 * clamp((0.36 - y) / 0.17, 0, 1) ** 1.5;
    return lean * (smoothstep(z, half - 0.6, half) - 0.5 * smoothstep(-z, half - 0.6, half));
  };
  const shell = hull(
    {
      ...{ length: m.length, width: m.width, top, rake },
      // Tucked in below, a soft hollow along the doors, and a shoulder below the windows.
      inset: (y, to) =>
        0.075 * clamp((0.44 - y) / 0.26, 0, 1) ** 1.6 +
        0.016 * smoothstep(y, 0.46, 0.6) * (1 - smoothstep(y, to - 0.27, to - 0.2)) +
        0.085 * clamp((y - to + 0.13) / 0.13, 0, 1) ** 2.2,
      corner: [0.27, 0.46],
      sill: 0.19,
      axles: m.axles,
      arch: m.radius + 0.055,
      hub: m.radius,
      crown: 0.035,
      bulge: 0.055,
    },
    detail,
  );
  const parts: Part[] = shell.body.map((geometry) => ({ geometry, surface: "paint", colour: "body" }));
  const add = (geometry: T.BufferGeometry, surface: Surface, colour: Paint, wear?: number) =>
    parts.push({ geometry, surface, colour, wear });

  // Cabin: five panels, each a little domed, with glass set on them.
  const xb = m.width / 2 - 0.075,
    xt = m.width / 2 - (m.height > 1.9 ? 0.15 : 0.235),
    yb = m.belt - 0.05,
    yt = m.height - 0.045;
  const panel = (a: Point, b: Point, c: Point, d: Point, dome: number) => {
    const [A, B, C, D] = [a, b, c, d].map((p) => new T.Vector3(...p)),
      out = B.clone().sub(A).cross(D.clone().sub(A)).normalize();
    return (u0: number, u1: number, v0: number, v1: number, lift = 0) => {
      const n = [1, 2, 6][detail];
      return sheet(
        steps(v0, v1, n).map((v) =>
          steps(u0, u1, n).map((u) => {
            const p = A.clone().lerp(B, u).lerp(D.clone().lerp(C, u), v);
            return p.addScaledVector(out, dome * (1 - (2 * u - 1) ** 2) * (1 - (2 * v - 1) ** 2) + lift).toArray();
          }),
        ),
      );
    };
  };
  const screen = panel([-xb, m.bonnet[1] - 0.05, foot], [xb, m.bonnet[1] - 0.05, foot], [xt, yt, brow], [-xt, yt, brow], 0.05),
    hatch = panel([xb, yb, rear], [-xb, yb, rear], [-xt, yt, end], [xt, yt, end], 0.04),
    left = panel([xb, yb, foot], [xb, yb, rear], [xt, yt, end], [xt, yt, brow], 0.03),
    right = panel([-xb, yb, rear], [-xb, yb, foot], [-xt, yt, brow], [-xt, yt, end], 0.03),
    roof = panel([-xt, yt, brow], [xt, yt, brow], [xt, yt, end], [-xt, yt, end], 0.045);
  for (const cut of [screen, hatch, left, right, roof]) add(cut(0, 1, 0, 1), "paint", "body");
  add(screen(0.05, 0.95, 0.09, 0.95, 0.005), "glass", tinted);
  if (m.height < 1.9) add(hatch(0.08, 0.92, 0.22, 0.92, 0.005), "glass", tinted);
  else for (const e of [0, 0.5]) add(hatch(e + 0.06, e + 0.45, 0.42, 0.9, 0.005), "glass", tinted);
  for (const [from, to] of m.windows) {
    add(left(from, to, 0.13, 0.9, 0.005), "glass", tinted);
    add(right(1 - to, 1 - from, 0.13, 0.9, 0.005), "glass", tinted);
  }
  const [axleBack, axleFront] = m.axles,
    lamp = m.bonnet[0] - 0.075;
  add(block(0, 0.45, 0, m.width - 0.52, 0.5, m.length - 0.5), "rubber", black);
  for (const e of [-1, 1]) {
    for (const z of m.axles) parts.push(...wheel(e * (m.width / 2 - 0.025), z, m.radius, 0.2, e, detail, m.spokes));
    // Lamps run round the corners: dark housings in front, red covers behind.
    add(shell.patch(e, lamp - 0.13, lamp, half, half - 0.42, 0.006), "glass", 0x23292d);
    add(shell.cap(1, lamp - 0.13, lamp, e > 0 ? 0.6 : -1, e > 0 ? 1 : -0.6, 0.006), "glass", 0x23292d);
    add(shell.patch(e, m.tail - 0.3, m.tail - 0.1, -half, -half + 0.3, 0.006), "paint", 0x8c1512, lacquer);
    add(shell.cap(-1, m.tail - 0.3, m.tail - 0.1, e > 0 ? 0.72 : -1, e > 0 ? 1 : -0.72, 0.006), "paint", 0x8c1512, lacquer);
    add(shell.patch(e, lamp - 0.1, lamp - 0.03, half - 0.02, half - 0.16, 0.01), "steel", 0xf6f8fa);
    add(shell.cap(1, lamp - 0.1, lamp - 0.03, e > 0 ? 0.7 : -0.92, e > 0 ? 0.92 : -0.7, 0.01), "steel", 0xf6f8fa);
  }
  const plate = half + 0.056;
  add(block(0, 0.45, plate, 0.52, 0.112, 0.014), "paint", 0xe8e8e2);
  add(block(0, m.tail - 0.4, -plate + 0.03, 0.52, 0.112, 0.06), "paint", 0xe5bd2c);
  add(shell.cap(1, 0.24, 0.375, -0.72, 0.72, 0.004), "rubber", black);
  add(shell.cap(1, lamp - 0.13, lamp - 0.01, -0.58, 0.58, 0.005), "rubber", black);
  add(shell.cap(-1, 0.21, 0.32, -0.85, 0.85, 0.004), "rubber", black);
  if (detail < 2) return parts;

  // What only somebody beside the car sees.
  const dark = (geometry: T.BufferGeometry) => add(geometry, "rubber", black);
  const doors = [m.windows[0][0], ...m.windows.slice(0, 2).map(([, to]) => to + 0.015)].map((u) => lerp(foot, rear, u));
  for (const e of [-1, 1]) {
    const line = (z: number, y0: number, y1: number) => dark(shell.patch(e, y0, y1, z, z - 0.009, 0.0015));
    doors.forEach((z, i) => {
      const beside = Math.abs(z - axleBack) < m.radius + 0.12;
      line(z, beside ? m.radius * 2 + 0.16 : 0.27, m.belt - 0.09);
      if (!i) return;
      const [x, , at] = shell.side(m.belt - 0.19, z + 0.16);
      add(block(e * (x + 0.012), m.belt - 0.19, at, 0.03, 0.026, 0.17), "paint", "body");
    });
    dark(shell.patch(e, 0.262, 0.271, doors[0], Math.max(doors[doors.length - 1], axleBack + m.radius + 0.07), 0.0015));
    // Shut line of the bonnet, belt trim, lower sill and lips of the arches.
    line(foot + 0.05, 0.62, m.bonnet[1] - 0.12);
    dark((e > 0 ? left : right)(0.05, 0.95, 0.055, 0.1, 0.006));
    dark(shell.patch(e, 0.19, 0.25, axleFront - m.radius - 0.06, axleBack + m.radius + 0.06, 0.004));
    if (m.cladding)
      for (const z of m.axles) {
        const lip = (r: number) =>
          steps(0, Math.PI, 12).map((a): Point => {
            const y = m.radius + Math.sin(a) * r,
              [x, , at] = shell.side(y, z - Math.cos(a) * r);
            return [e * (x + 0.012), Math.max(y, 0.2), at];
          });
        dark(sheet([lip(m.radius + 0.055), lip(m.radius + 0.125)], e < 0));
      }
    const mz = lerp(foot, rear, m.windows[0][0]) - 0.02;
    add(new T.SphereGeometry(0.1, 10, 7).scale(1.05, 0.72, 0.62).translate(e * (m.width / 2 + 0.075), m.belt + 0.07, mz), "paint", "body");
    add(new T.PlaneGeometry(0.16, 0.1).rotateY(Math.PI).translate(e * (m.width / 2 + 0.075), m.belt + 0.07, mz - 0.064), "glass", 0x8898a0);
    dark(block(e * (m.width / 2 - 0.02), m.belt + 0.03, mz, 0.12, 0.03, 0.06));
    // Lamps below the bumper, a pale band in the red covers, and a reflector.
    add(shell.cap(1, 0.27, 0.34, e > 0 ? 0.76 : -0.9, e > 0 ? 0.9 : -0.76, 0.006), "steel", 0xd9dee1);
    add(shell.patch(e, m.tail - 0.25, m.tail - 0.2, -half + 0.03, -half + 0.2, 0.013), "paint", 0xe7d9d2, lacquer);
    add(shell.patch(e, 0.34, 0.37, -half + 0.02, -half + 0.2, 0.004), "paint", 0x7a1411);
    add(new T.CylinderGeometry(0.03, 0.03, 0.09, 8).rotateX(Math.PI / 2).translate(e * 0.42, 0.235, -half + 0.03), "steel", chrome);
    dark(block(e * 0.3 - 0.1, m.bonnet[1] + 0.012, foot - 0.02, 0.5, 0.012, 0.018));
  }
  for (let i = 0; i < 7; i++) {
    dark(block((i - 3) * 0.055, 0.45, plate + 0.0085, 0.03, 0.06, 0.002));
    dark(block((i - 3) * 0.055, m.tail - 0.4, -plate - 0.0015, 0.03, 0.06, 0.002));
  }
  for (let i = 0; i < 3; i++) add(shell.cap(1, lamp - 0.115 + i * 0.036, lamp - 0.107 + i * 0.036, -0.56, 0.56, 0.012), "steel", chrome);
  // The two doors at the back of a van.
  if (m.height > 1.9) {
    dark(shell.cap(-1, 0.34, m.tail - 0.16, -0.012, 0.012, 0.003));
    dark(hatch(0.497, 0.503, 0, 1, 0.004));
  }
  return parts;
}

const shapes = new Map<string, [body: T.BufferGeometry, rest: T.BufferGeometry]>();
/** The painted shell of a car, in white, and everything else. */
function shapeOf(kind: Kind, detail: Detail) {
  const key = kind + detail;
  let shape = shapes.get(key);
  if (!shape) {
    const parts = carParts(models[kind], detail);
    const [body, rest] = [true, false].map((painted) =>
      mergeGeometries(
        parts.flatMap(({ geometry, surface, colour, wear }) =>
          (colour === "body") !== painted ? [] : [coat(geometry, surface, colour === "body" ? 0xffffff : colour, painted ? lacquer : wear)],
        ),
      ),
    );
    shapes.set(key, (shape = [body, rest]));
  }
  return shape;
}

export interface Car {
  x: number;
  y: number;
  z: number;
  yaw: number;
  kind: Kind;
  colour: T.ColorRepresentation;
}

/** What stands in English car parks: mostly white, grey and black. */
const carPaints = [0xe9eae8, 0x2b2f35, 0x7c1a1c, 0x1d2a44, 0x9ca2a7, 0x24507e];
const rare = [0x5b6166, 0xd8d3c4, 0x2f4a3a, 0xb5551f, 0x101215, 0x6f8aa0];

/** The car for a colour of `carPaints`. The same place always gets the same car. */
export function carAt(plan: Club, x: number, y: number, z: number, paint: number): Car {
  const luck = randomStream((plan.seed + Math.round(x * 5171 + z * 911)) >>> 0);
  luck();
  const kinds: Kind[] = ["hatchback", "hatchback", "hatchback", "saloon", "estate", "suv", "suv", "van"],
    kind = kinds[Math.floor(luck() * kinds.length)];
  return {
    x: x + (luck() - 0.5) * 0.24,
    y,
    z: z + (luck() - 0.5) * 0.3,
    yaw: (luck() < 0.4 ? Math.PI : 0) + (luck() - 0.5) * 0.05,
    kind,
    colour: kind === "van" && luck() < 0.7 ? carPaints[0] : luck() < 0.35 ? rare[Math.floor(luck() * rare.length)] : carPaints[paint],
  };
}

/** Put parked cars in place. Those near to the eye are drawn in full, one draw for the paint of each model and one for the rest. */
export function park(parent: T.Object3D, palette: Palette, cars: Car[]) {
  if (!cars.length) return;
  const place = new T.Matrix4(),
    tone = new T.Color(),
    at = ({ x, y, z, yaw }: Car) => place.makeRotationY(yaw).setPosition(x, y, z);
  const members = cars.map((car) => {
    const [plain, light] = ([0, 1] as const).map((detail) => {
      const [body, rest] = shapeOf(car.kind, detail),
        painted = body.clone(),
        { color } = painted.attributes;
      tone.set(car.colour);
      for (let i = 0; i < color.count; i++) color.setXYZ(i, tone.r, tone.g, tone.b);
      return mergeGeometries([painted, rest]).applyMatrix4(at(car));
    });
    return { x: car.x, z: car.z, light, plain };
  });
  // One plain body, stretched to the size of each car, throws all shadows.
  const outwards = [...cars].sort((a, b) => Math.abs(a.z) - Math.abs(b.z)),
    plain = models.hatchback,
    shade = new T.InstancedMesh(shapeOf("hatchback", 0)[0].clone(), palette.solid, cars.length);
  outwards.forEach((car, i) => {
    const { width, height, length } = models[car.kind];
    shade.setMatrixAt(i, at(car).scale(new T.Vector3(width / plain.width, height / plain.height, length / plain.length)));
  });
  shadowsOf(shade, 0);
  parent.add(shade);
  if (!palette.near) return flock(parent, palette, members, 0, () => {});
  const full = [...new Set(cars.map(({ kind }) => kind))].map((kind) => {
    const most = cars.filter((car) => car.kind === kind).length,
      meshes = shapeOf(kind, 2).map((geometry) => new T.InstancedMesh(geometry.clone(), palette.solid, most));
    for (const mesh of meshes) Object.assign(mesh, { visible: false, receiveShadow: true });
    parent.add(...meshes);
    return { kind, meshes };
  });
  flock(parent, palette, members, palette.near * 0.33, (near) => {
    for (const { kind, meshes } of full) {
      const mine = near.filter((i) => cars[i].kind === kind);
      meshes.forEach((mesh, rest) => {
        mesh.visible = mine.length > 0;
        if (!mine.length) return;
        mesh.count = mine.length;
        mine.forEach((i, k) => {
          mesh.setMatrixAt(k, at(cars[i]));
          mesh.setColorAt(k, tone.set(rest ? 0xffffff : cars[i].colour));
        });
        mesh.instanceMatrix.needsUpdate = mesh.instanceColor!.needsUpdate = true;
        mesh.computeBoundingSphere();
      });
    }
  });
}

/** The bay of the team bus. */
export function coach(s: Structure, p: Plot, plan: Club) {
  const { box: b, use } = s,
    { level } = p.row,
    l = 6 + level * 1.55;
  use("asphalt");
  b(0, 0.05, 0, p.width, 0.12, p.depth, asphalt);
  for (const z of [-2, 2]) s.mark(0, 0.115, z, l + 5, 0.12, pale);
  for (const e of [-1, 1]) s.mark(e * (l / 2 + 2.5), 0.115, 0, 0.12, 4, pale);
  bus(s, level, 0.11, plan);
}

/** A coach in the colours of the club, longer and higher with each level. It drives towards +x and stands on `ground`. */
export function bus(s: Structure, level: number, ground: number, plan: Club) {
  const { box: b, use } = s,
    l = 6 + level * 1.55,
    h = 2.1 + level * 0.31;
  s.pool({ x: l / 2 + 5, z: 0, height: 2.4, spread: [4, 1.2], reach: 5, colour: 0xfff0d0, power: 0.8 });
  const half = l / 2,
    top = h + 0.4,
    width = 2.55,
    radius = 0.49,
    front = half * 0.68,
    axles = level >= 4 ? [-l * 0.31 - 0.2, -l * 0.31 + 1.05, front] : [-l * 0.31, front];
  const shell = hull(
    {
      length: l,
      width,
      top: (z) => top - 0.16 * (1 - clamp((half - Math.abs(z)) / 0.4, 0, 1)) ** 2,
      inset: (y, to) =>
        0.05 * clamp((0.55 - y) / 0.25, 0, 1) + 0.05 * smoothstep(y, 1.3, to) + 0.24 * clamp((y - to + 0.3) / 0.3, 0, 1) ** 2.4,
      corner: [0.3, 0.42],
      sill: 0.3,
      axles,
      arch: radius + 0.08,
      hub: radius,
      crown: 0.05,
      bulge: 0,
      // The windscreen leans back.
      rake: (y, z) =>
        0.34 * clamp((y - 1.1) / (top - 1.1), 0, 1) ** 1.5 * smoothstep(z, half - 1.6, half) -
        0.08 * clamp((y - 1.1) / top, 0, 1) * smoothstep(-z, half - 0.8, half),
    },
    2,
  );
  // An old bus is dull and dirty. A clear coat shows no wear.
  const gloss = s.wear > 0.15 ? s.wear : lacquer;
  const add = (geometry: T.BufferGeometry, surface: Surface, colour: T.ColorRepresentation, wear?: number) =>
    s.shape(geometry.rotateY(Math.PI / 2).translate(0, ground, 0), surface, colour, wear);
  const small: typeof add = (...part) => s.near(() => add(...part)),
    flat: typeof add = (...part) => s.noShadow(() => add(...part));
  for (const part of shell.body) add(part, "paint", plan.primary, gloss);
  const sill = top * 0.5 + 0.02,
    head = top - 0.34;
  for (const e of [-1, 1]) {
    // One band of dark glass runs along the side. Thin joints divide it.
    const from = -half + 0.5,
      to = e < 0 ? half - 1.55 : half - 1.2;
    flat(shell.patch(e, sill, head, from, to, 0.012, 0.25, 0), "glass", tinted, s.wear);
    const n = Math.max(3, Math.round((to - from) / 1.45));
    for (let i = 1; i < n; i++)
      small(shell.patch(e, sill, head, lerp(from, to, i / n), lerp(from, to, i / n) + 0.035, 0.016), "rubber", black, 0);
    small(shell.patch(e, sill - 0.05, sill, from - 0.06, to, 0.013), "rubber", black, 0);
    // Two slanting bands in the second colour behind the wheels.
    for (const [z, wide] of [
      [-half + 0.62, 0.42],
      [-half + 1.22, 0.16],
    ])
      flat(shell.patch(e, 0.34, sill - 0.06, z, z + wide, 0.006, 0.55, 0.55), "paint", plan.secondary, gloss);
    // Flaps of the luggage hold, between the axles.
    const start = axles[axles.length - 2] + 0.75,
      stop = front - 0.75,
      flaps = Math.max(1, Math.round((stop - start) / 1.5));
    for (let i = 0; i <= flaps; i++)
      small(
        shell.patch(e, 0.36, sill - 0.12, lerp(start, stop, i / flaps), lerp(start, stop, i / flaps) + 0.012, 0.003),
        "rubber",
        black,
        0,
      );
    small(shell.patch(e, 0.355, 0.367, start, stop, 0.003), "rubber", black, 0);
    small(shell.patch(e, sill - 0.13, sill - 0.12, start, stop, 0.003), "rubber", black, 0);
    for (let i = 0; i < flaps; i++)
      small(block(e * (width / 2 + 0.002), 0.47, lerp(start, stop, (i + 0.5) / flaps), 0.02, 0.035, 0.16), "steel", 0x8b9195, s.wear);
    for (let i = 0; i < 4; i++)
      small(shell.patch(e, 0.75 + i * 0.09, 0.8 + i * 0.09, -half + 0.2, -half + 0.52, 0.004), "rubber", 0x1d2023, 0);
    flat(shell.patch(e, sill - 0.1, head + 0.03, half - 0.005, half - 0.62, 0.014), "glass", tinted, s.wear);
    for (const z of axles)
      for (const [i, part] of wheel(e * (width / 2 - 0.035), z, radius, z === front || level < 4 ? 0.29 : 0.31, e, 2, 10).entries())
        (i < 2 ? add : small)(part.geometry, part.surface, part.colour as T.ColorRepresentation, part.surface === "rubber" ? 0 : s.wear);
    // Mirrors hang in front of the screen like ears.
    const mx = e * (width / 2 + 0.1);
    add(block(mx, top - 0.42, half - 0.02, 0.05, 0.05, 0.6), "rubber", black, 0);
    add(block(mx, top - 0.66, half + 0.24, 0.2, 0.44, 0.11), "rubber", black, 0);
    flat(new T.PlaneGeometry(0.16, 0.38).rotateY(Math.PI).translate(mx, top - 0.66, half + 0.183), "glass", 0x8a9aa2, 0);
    s.sign(
      plan.club,
      Math.min(0.35, half * 0.08),
      sill * 0.62 + 0.13,
      e * (width / 2 + 0.012),
      Math.min(l * 0.42, 5.6),
      0.5,
      plan.primary,
      e === 1 ? 0 : Math.PI,
    );
  }
  // Door on the side of the kerb.
  flat(shell.patch(-1, 0.33, head, half - 1.42, half - 0.66, 0.013), "glass", 0x151c20, s.wear);
  for (const z of [half - 1.44, half - 1.05, half - 0.66])
    small(shell.patch(-1, 0.33, head + 0.02, z, z + 0.04, 0.018), "rubber", black, 0);
  // Front: screen, wipers, grille and plate.
  const screen = steps(sill - 0.1, head + 0.03, 8).map((y) =>
    steps(-1, 1, 8).map((k): Point => {
      const [x, , z] = shell.side(y, half);
      return [k * (x + 0.004), y, z + 0.014 + 0.03 * (1 - k * k)];
    }),
  );
  flat(sheet(screen), "glass", tinted, s.wear);
  for (const e of [-1, 1]) small(block(e * 0.42, sill + 0.02, half - 0.02, 0.8, 0.02, 0.03).rotateZ(e * 0.02), "rubber", black, 0);
  add(block(0, 0.75, half, 1.1, 0.24, 0.03), "rubber", black, 0);
  for (let i = 0; i < 4; i++) small(block(0, 0.67 + i * 0.055, half + 0.012, 1.06, 0.012, 0.02), "steel", chrome, s.wear);
  flat(block(0, 0.45, half + 0.005, 0.52, 0.112, 0.02), "paint", 0xe8e8e2, 0);
  flat(block(0, 0.62, -half - 0.005, 0.52, 0.112, 0.02), "paint", 0xe5bd2c, 0);
  flat(
    sheet(steps(sill + 0.05, head - 0.1, 4).map((y) => steps(0.8, -0.8, 4).map((x): Point => [x, y, shell.side(y, -half)[2] - 0.012]))),
    "glass",
    tinted,
    s.wear,
  );
  for (let i = 0; i < 6; i++) small(block(0, 0.86 + i * 0.05, -half - 0.004, 1.3, 0.022, 0.02), "rubber", 0x1d2023, 0);
  add(block(0, 0.62, 0, width - 0.75, 0.66, l - 0.7), "rubber", black, 0);
  use("paint");
  b(-half * 0.1, top + ground + 0.08, 0, l * 0.36, 0.3, 1.6, trim);
  b(half * 0.55, top + ground - 0.02, 0, 0.8, 0.1, 0.8, trim);
  use("rubber");
  b(-half * 0.1, top + ground + 0.208, 0, l * 0.36 - 0.5, 0.03, 1.2, 0x33383b);
  for (const e of [-1, 1]) {
    s.lamp(0.25, -half - 0.005, 1.1, e * 0.86, 0.04, 0.52, 0.17, 0xc13128);
    s.lamp(0.9, half + 0.012, 0.79, e * 0.78, 0.04, 0.17, 0.36, 0xfff6d5);
    b(half + 0.01, 0.55, e * 0.78, 0.03, 0.12, 0.3, 0xd98e2b);
  }
}
