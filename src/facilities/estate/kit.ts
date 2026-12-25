import * as T from "three";
import { mergeGeometries } from "three/examples/jsm/utils/BufferGeometryUtils.js";
import type { Point } from "./architecture";

// Clothes, boots and cushions of the dressing room. All are nets of points
// with a `uv` in metres. `fine` false gives the shapes for Low and for shadows.

/** Cloth is darker in its folds than the light of the room can tell. Call it after `coat`. */
export function creased(geometry: T.BufferGeometry) {
  const { color } = geometry.attributes,
    shade = geometry.userData.shade as number[] | undefined;
  shade?.forEach((k, i) => color.setXYZ(i, color.getX(i) * k, color.getY(i) * k, color.getZ(i) * k));
  return geometry;
}

/** A surface through rows of points. `closed` joins the ends of each row. */
function net(rows: Point[][], closed = false) {
  const count = rows[0].length,
    position: number[] = [],
    uv: number[] = [],
    index: number[] = [];
  const gap = (a: Point, b: Point) => Math.hypot(a[0] - b[0], a[1] - b[1], a[2] - b[2]);
  rows.forEach((row, j) => {
    let along = 0;
    row.forEach((point, i) => {
      if (i) along += gap(point, row[i - 1]);
      position.push(...point);
      uv.push(along, j ? uv[((j - 1) * count + i) * 2 + 1] + gap(point, rows[j - 1][i]) : 0);
      if (!i || !j) return;
      const d = j * count + i;
      index.push(d - count - 1, d - count, d, d - count - 1, d, d - 1);
    });
  });
  const geometry = new T.BufferGeometry();
  geometry.setAttribute("position", new T.Float32BufferAttribute(position, 3));
  geometry.setAttribute("uv", new T.Float32BufferAttribute(uv, 2));
  geometry.setIndex(index);
  geometry.computeVertexNormals();
  if (closed) {
    const { normal } = geometry.attributes,
      a = new T.Vector3(),
      b = new T.Vector3();
    for (let j = 0; j < rows.length; j++) {
      const [first, last] = [j * count, (j + 1) * count - 1];
      a.fromBufferAttribute(normal, first).add(b.fromBufferAttribute(normal, last)).normalize();
      normal.setXYZ(first, a.x, a.y, a.z);
      normal.setXYZ(last, a.x, a.y, a.z);
    }
  }
  return geometry;
}

/** Rings around the y axis. Each has a height, half its width and depth, and where its middle lies on z. From the lowest inside to the top. */
function turned(rings: [y: number, x: number, z: number, at?: number][], sides: number, square = 1) {
  const bend = (v: number) => Math.sign(v) * Math.abs(v) ** square;
  return net(
    rings.map(([y, x, z, at = 0]) =>
      Array.from({ length: sides + 1 }, (_, i): Point => {
        const a = (-i / sides) * Math.PI * 2;
        return [x * bend(Math.cos(a)), y, at + z * bend(Math.sin(a))];
      }),
    ),
    true,
  );
}

const mix = T.MathUtils.lerp,
  ease = T.MathUtils.smoothstep;

/** A shirt on a hanger with its back to +z. The middle of the collar is the origin. `luck` 0..1 gives each its own folds. */
export function shirt(luck: number, fine: boolean) {
  const [across, down, around, along] = fine ? [40, 28, 18, 10] : [10, 6, 8, 3];
  const turn = luck * 6.28;
  // Half the width of the body at a height, and how far the cloth stands off the middle.
  const width = (y: number) =>
    y > -0.24
      ? mix(0.262, 0.222, ease(y, -0.24, -0.1))
      : mix(0.262, 0.268, ease(-y, 0.4, 0.72)) - 0.014 * Math.sin(ease(-y, 0.24, 0.7) * Math.PI);
  const shoulder = (x: number) => (Math.abs(x) < 0.082 ? -0.004 : -0.004 - (Math.abs(x) - 0.082) * 0.34);
  // Cloth falls from the ends of the hanger. The folds grow on their way to the hem.
  const fold = (x: number, y: number) => {
    const low = ease(-y, 0.05, 0.74);
    return (
      Math.sin(x * 41 + turn + y * 2.4 + Math.sin(y * 7 + turn) * 0.7) * 0.0115 * low +
      Math.sin(x * 19 - turn * 1.7 - y * 3.1) * 0.0125 * low +
      // Creases run from the armpits towards the middle.
      Math.sin((Math.abs(x) * 0.8 + y) * 52 + turn * 2.3) *
        0.0042 *
        ease(Math.abs(x), 0.05, 0.2) *
        ease(-y, 0.1, 0.2) *
        (1 - ease(-y, 0.34, 0.6))
    );
  };
  const face = (side: number) => {
    const shade: number[] = [];
    const sheet = net(
      Array.from({ length: down + 1 }, (_, j) =>
        Array.from({ length: across + 1 }, (_, i): Point => {
          const a = ((i / across) * 2 - 1) * 1.5708 * side,
            sway = Math.sin(a),
            middle = Math.max(0, Math.cos(a)),
            // The collar lies lower in front.
            top = shoulder(sway * 0.222) - (side < 0 ? 0.06 * (1 - ease(Math.abs(sway * 0.222), 0.02, 0.085)) : 0),
            y = mix(-0.72 + 0.008 * Math.sin(sway * 5 + turn), top, j / down);
          const open = middle ** 0.75 * (0.03 + 0.024 * ease(-y, 0.02, 0.3)) * (0.35 + 0.65 * ease(top - y, 0, 0.09));
          const wave = fold(sway * width(y), y) * middle ** 0.5;
          shade.push(T.MathUtils.clamp(1 + side * wave * 26, 0.62, 1.16));
          return [sway * width(y), y, side * open + wave];
        }),
      ),
    );
    sheet.userData.shade = shade;
    return sheet;
  };
  const sleeve = (e: number, from: number, to: number, rows: number, wide: number) =>
    net(
      Array.from({ length: rows + 1 }, (_, j) => {
        const t = mix(from, to, j / rows),
          middle = [mix(0.198, 0.318, t), mix(-0.142, -0.315, t) + 0.02 * Math.sin(t * Math.PI)],
          half = [mix(0.016, 0.078, t) * wide, mix(0.1, 0.044, t) * wide];
        return Array.from({ length: around + 1 }, (_, i): Point => {
          const a = (i / around) * Math.PI * 2 * e,
            crease = 1 + 0.16 * Math.sin(a * 3 + turn + t * 4) * t;
          return [
            e * (middle[0] + half[0] * Math.cos(a)),
            middle[1] + half[1] * Math.cos(a),
            // It starts flat inside the body, so that no gap opens at the seam.
            Math.sin(a) * mix(0.036, 0.03, t) * mix(0.2, 1, ease(t, -0.05, 0.3)) * wide * crease + 0.006 * Math.sin(t * 5 + turn) * t,
          ];
        });
      }),
      true,
    );
  const cloth = [face(1), face(-1), sleeve(-1, 0, 0.9, along, 1), sleeve(1, 0, 0.9, along, 1)];
  const collar = turned(
    [
      [-0.014, 0.0885, 0.036],
      [0.0, 0.0835, 0.037],
      [0.0095, 0.0785, 0.036],
      [0.0105, 0.0745, 0.032],
      [-0.012, 0.0745, 0.03],
    ],
    fine ? 28 : 10,
  );
  // The front of the collar hangs lower than the neck.
  const { position } = collar.attributes;
  for (let i = 0; i < position.count; i++) position.setY(i, position.getY(i) - 0.055 * ease(-position.getZ(i), 0, 0.034));
  collar.computeVertexNormals();
  return {
    cloth,
    trim: [collar, sleeve(-1, 0.9, 1, 1, 1.03), sleeve(1, 0.9, 1, 1, 1.03)],
    /** What shows inside the collar. */
    inside: turned(
      [
        [-0.034, 0.08, 0.034],
        [-0.036, 0.001, 0.001],
      ],
      12,
    ),
  };
}

/** A cushion around the origin of its lower side, with `seams` across. It sags where people sit. */
export function cushion(width: number, height: number, depth: number, fine: boolean, seams = 0, sag = 0) {
  const roll = Math.min(0.03, height * 0.55),
    // Distance from the edge, and how far the cloth has dropped there.
    rim: [number, number][] = fine
      ? [
          [0, height],
          [0, roll],
          [roll * 0.13, roll * 0.5],
          [roll * 0.5, roll * 0.13],
          [roll, 0],
        ]
      : [
          [0, height],
          [0, roll * 0.6],
          [roll * 0.6, 0],
        ];
  const line = (size: number, steps: number) => {
    const inner = size - 2 * rim[rim.length - 1][0];
    const middle = Array.from({ length: steps - 1 }, (_, i): [number, number] => [((i + 1) / steps - 0.5) * inner, 0]);
    return [
      ...rim.map(([d, drop]): [number, number] => [d - size / 2, drop]),
      ...middle,
      ...rim.map(([d, drop]): [number, number] => [size / 2 - d, drop]).reverse(),
    ];
  };
  const xs = line(width, fine ? Math.max(10, seams * 8) : 4),
    zs = line(depth, fine ? 10 : 3);
  const lobes = seams + 1;
  const geometry = net(
    [...zs].reverse().map(([z, dz]) =>
      xs.map(([x, dx]): Point => {
        const drop = Math.min(height, Math.hypot(dx, dz)),
          [u, v] = [x / width + 0.5, z / depth + 0.5],
          plump =
            0.16 * height * Math.min(1, Math.abs(Math.sin(u * lobes * Math.PI)) * 1.6) ** 0.6 * Math.min(1, Math.sin(v * Math.PI) * 1.5),
          hollow = sag * Math.exp(-(((u - 0.5) * 3.1) ** 2) - ((v - 0.52) * 3.2) ** 2);
        return [x, height - drop + (drop > roll ? 0 : plump - hollow), z];
      }),
    ),
  );
  const { uv } = geometry.attributes;
  // Unfold the sides, so that the weave runs on over the edge.
  let k = 0;
  for (const [z, dz] of [...zs].reverse()) for (const [x, dx] of xs) uv.setXY(k++, x + Math.sign(x) * dx, -(z + Math.sign(z) * dz));
  return geometry;
}

/** One football boot, its toe to +z, with the studs on y = 0. The parts have different colours. */
export function boot(fine: boolean) {
  // Along the foot: place, half the width, height, and how far its middle leans to the inside.
  const shape: [number, number, number, number][] = [
    [-0.139, 0.008, 0.052, 0],
    [-0.133, 0.023, 0.084, 0],
    [-0.115, 0.031, 0.099, 0],
    [-0.085, 0.034, 0.101, 0],
    [-0.045, 0.034, 0.1, 0.001],
    [-0.008, 0.036, 0.09, 0.003],
    [0.03, 0.041, 0.071, 0.005],
    [0.064, 0.0455, 0.057, 0.006],
    [0.096, 0.044, 0.047, 0.005],
    [0.122, 0.035, 0.039, 0.003],
    [0.138, 0.02, 0.031, 0],
    [0.145, 0.005, 0.022, 0],
  ];
  const sides = fine ? 14 : 6,
    low = 0.018;
  const picked = fine ? shape : shape.filter((_, i) => i % 3 === 0 || i === shape.length - 1);
  const upper = net(
    picked.map(([z, w, h, lean]) =>
      Array.from({ length: sides + 1 }, (_, i): Point => {
        const a = (i / sides) * Math.PI * 2,
          [c, s] = [Math.cos(a), Math.sin(a)];
        // Wide at the ball of the foot, narrow at the laces.
        const y = s < 0 ? low : low + (h - low) * s ** 0.9;
        return [lean + w * Math.sign(c) * Math.abs(c) ** (s < 0 ? 0.5 : 0.8), y, z];
      }),
    ),
    true,
  );
  const plate = turned(
    [
      [0.011, 0.001, 0.001],
      [0.011, 0.036, 0.138, 0.002],
      [0.02, 0.041, 0.144, 0.003],
      [0.024, 0.036, 0.138, 0.003],
    ],
    fine ? 22 : 8,
    0.82,
  );
  const { position } = plate.attributes;
  // The sole is narrow under the heel and the arch.
  for (let i = 0; i < position.count; i++) {
    const z = position.getZ(i);
    position.setX(i, position.getX(i) * (z > 0.02 ? 1.12 : mix(0.82, 1.12, ease(z, -0.05, 0.03))) + 0.004 * ease(z, -0.05, 0.06));
  }
  const studs = [
    [-0.024, 0.1],
    [0.03, 0.1],
    [-0.032, 0.055],
    [0.038, 0.055],
    [-0.019, -0.075],
    [0.021, -0.075],
    [-0.019, -0.113],
    [0.021, -0.113],
  ].map(([x, z]) => new T.CylinderGeometry(0.0065, 0.0045, 0.012, 6).translate(x, 0.006, z));
  const opening = turned(
    [
      [0.094, 0.0285, 0.041, -0.076],
      [0.1035, 0.0275, 0.0405, -0.076],
      [0.104, 0.0235, 0.036, -0.076],
      [0.082, 0.0225, 0.034, -0.076],
    ],
    fine ? 18 : 8,
  );
  const hollow = turned(
    [
      [0.084, 0.024, 0.036, -0.076],
      [0.082, 0.001, 0.001, -0.076],
    ],
    fine ? 14 : 6,
  );
  const laces = Array.from({ length: 5 }, (_, i) => {
    const t = i / 4,
      z = mix(-0.012, 0.046, t);
    return new T.BoxGeometry(mix(0.034, 0.026, t), 0.004, 0.006).rotateX(0.5).translate(0.004, mix(0.0935, 0.0665, t), z);
  });
  return {
    upper: mergeGeometries([upper, opening]),
    sole: fine ? mergeGeometries([plate, ...studs]) : plate,
    laces: fine ? mergeGeometries(laces) : undefined,
    hollow,
  };
}

/** A towel over a hook or a bar: a cloth with soft folds, `height` long, its upper edge at the origin. */
export function towel(width: number, height: number, luck: number, fine: boolean) {
  const [across, down] = fine ? [28, 14] : [8, 3];
  const face = (side: number) => {
    const shade: number[] = [];
    const sheet = net(
      Array.from({ length: down + 1 }, (_, j) =>
        Array.from({ length: across + 1 }, (_, i): Point => {
          const u = ((i / across) * 2 - 1) * side,
            t = 1 - j / down,
            // Gathered at the hook, wide at the lower end.
            wide = width * mix(0.16, 0.5, ease(t, 0, 0.45) ** 0.7),
            pleat = Math.sin(u * 9 + luck * 6) * 0.016 + Math.sin(u * 4.3 - luck * 9) * 0.014;
          shade.push(T.MathUtils.clamp(1 + side * pleat * 18, 0.6, 1.15));
          return [
            u * wide,
            -t * height * (1 - 0.06 * u * u) + 0.01 * Math.cos(u * 3),
            side * 0.012 * (1 - u * u) + pleat * mix(1.3, 0.8, t) + 0.02 * (1 - t),
          ];
        }),
      ),
    );
    sheet.userData.shade = shade;
    return sheet;
  };
  return [face(1), face(-1)];
}
