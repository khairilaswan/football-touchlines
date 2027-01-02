import * as T from "three";
import { kitCut, type KitPattern } from "../components/kitDesign";
import type { Point } from "../facilities/estate/architecture";
import { coat } from "../facilities/estate/materials";
import { creased, cushion, shirt } from "../facilities/estate/kit";
import { cloths, type KindId } from "./looks";
import { officeBuilders } from "./officeFurniture";
import { pitch, unfold, type Bench } from "./shapes";

// Every piece of furniture, built in code. A piece stands around the origin
// with its back to -z. Pieces of a wall start at their own lower edge, and
// lamps under the ceiling hang down from 0.

/** How much of the second colour lies at a place of a hanging shirt, in metres from its collar. */
function printed(pattern: KitPattern, x: number, y: number, sleeve: boolean): number {
  switch (pattern) {
    case "stripes":
      return Number(!sleeve && Math.floor((x + 0.4) / 0.062) % 2 === 1);
    case "pinstripes":
      return Number(!sleeve && ((x + 0.4) / 0.045) % 1 < 0.22);
    case "hoops":
      return Number(Math.floor((y + 1) / 0.085) % 2 === 1);
    case "halves":
      return Number(!sleeve && x > 0);
    case "sash":
      return Number(!sleeve && Math.abs(x + (y + 0.36) * 0.75) < 0.06);
    case "chevron":
      return Number(!sleeve && Math.abs(y + 0.26 - Math.abs(x) * 0.6) < 0.04);
    case "wide_stripes":
      return Number(!sleeve && Math.abs(Math.abs(x) - 0.154) < 0.075);
    case "centre_stripe":
      return Number(!sleeve && Math.abs(x) < 0.106);
    case "chest_band":
      return Number(!sleeve && Math.abs(y + 0.36) < 0.08);
    case "quarters":
      return Number(sleeve ? x < 0 : x > 0 === y > -0.37);
    case "checks":
      return Number((Math.floor((x + 1.06) / 0.106) + Math.floor((y + 1) / 0.1)) % 2 === 0);
    case "diamonds":
      return Number(Math.abs(((x + 0.96) % 0.16) - 0.08) / 0.08 + Math.abs(((y + 1) % 0.24) - 0.12) / 0.12 < 1);
    case "diagonals":
      return Number((x * 0.83 + y + 2) % 0.2 < 0.1);
    case "zigzag":
      return Number((y + 2 + Math.abs(((x + 0.96) % 0.14) - 0.07) * 0.9) % 0.16 < 0.08);
    case "yoke":
      return Number(sleeve || y > -0.25);
    case "fade":
      return sleeve ? 0 : T.MathUtils.smoothstep(-y, 0.24, 0.72);
    default:
      return 0;
  }
}

type Build = (b: Bench) => void;
const dark = 0x1c1d20,
  paper = 0xeae6dc,
  leaf = [0x3d6a3a, 0x4c7a42, 0x2f5a35, 0x5a8848];
const inks = [0x9c3b2e, 0x2c4a6b, 0xd0b27a, 0x3f5f4a, 0xe4ddcd, 0x6b4a5c, 0x23272e, 0xb9793f, 0x7c8b93];

const pillow = (b: Bench, size: Point, colour: T.ColorRepresentation, at: Point, turn?: Point, surface = b.cloth) =>
  b.add(cushion(...size, b.fine), surface, colour, at, turn);
/** A cushion that leans against a back. */
const scatter = (b: Bench, colour: T.ColorRepresentation, [x, y, z]: Point, yaw = 0, size = 0.44) => {
  for (const e of [1, -1]) {
    const half = cushion(size, 0.07, size, b.fine);
    if (e < 0) half.rotateX(Math.PI);
    b.add(half.rotateX(Math.PI / 2 - 0.32), "fabric", colour, [x, y, z], [0, yaw, 0]);
  }
};

function books(b: Bench, from: number, to: number, y: number, z: number, high: number, deep: number) {
  let x = from;
  while (x < to - 0.05) {
    const wide = 0.018 + b.luck() * 0.032,
      tall = high * (0.62 + b.luck() * 0.3),
      lean = b.luck() > 0.93 ? 0.12 : 0;
    b.s.use("paint");
    b.s.box(x + wide / 2, y + tall / 2, z + (b.luck() - 0.5) * 0.02, wide - 0.002, tall, deep * (0.75 + b.luck() * 0.2), inks[Math.floor(b.luck() * inks.length)], 0, lean);
    x += wide + lean * 0.12;
    if (b.luck() > 0.94) x += 0.09;
  }
}

/** A football. The dark patches lie a little above the skin. */
function ball(b: Bench, [x, y, z]: Point, r: number, patch: T.ColorRepresentation = 0x1b1d22) {
  b.add(new T.SphereGeometry(r, b.fine ? 32 : 12, b.fine ? 20 : 8), "paint", 0xf0efe9, [x, y, z]);
  const { position } = new T.IcosahedronGeometry(1).attributes,
    seen = new Set<string>(),
    up = new T.Vector3(0, 0, 1),
    way = new T.Vector3();
  for (let i = 0; i < position.count; i++) {
    way.fromBufferAttribute(position, i).normalize();
    const key = way.toArray().map((v) => v.toFixed(2)).join();
    if (seen.has(key)) continue;
    seen.add(key);
    const cap = new T.SphereGeometry(r * 1.004, 5, 2, 0, Math.PI * 2, 0, 0.36).rotateX(Math.PI / 2);
    b.add(cap.applyQuaternion(new T.Quaternion().setFromUnitVectors(up, way)), "paint", patch, [x, y, z]);
  }
}

/** A cup in one of four shapes. Its name decides which. */
export function cup(b: Bench, name: string, [x, y, z]: Point, height: number) {
  const code = [...name].reduce((n, c) => (n * 31 + c.charCodeAt(0)) >>> 0, 7),
    metal = code % 3 ? 0xc9cdd0 : 0xd2a94e,
    h = height,
    shape = code % 4;
  b.turned([[0, 0], [0.2 * h, 0], [0.2 * h, 0.13 * h], [0.15 * h, 0.16 * h], [0, 0.16 * h]], "paint", 0x1d1b1a, [x, y, z]);
  const profile: [number, number][] =
    shape === 0
      ? [[0.14, 0.16], [0.05, 0.22], [0.04, 0.34], [0.09, 0.4], [0.2, 0.56], [0.25, 0.78], [0.27, 1], [0.255, 1], [0.2, 0.7], [0, 0.55]]
      : shape === 1
        ? [[0.15, 0.16], [0.06, 0.2], [0.05, 0.3], [0.16, 0.4], [0.24, 0.52], [0.22, 0.68], [0.17, 0.78], [0.21, 0.86], [0.2, 0.86], [0, 0.8]]
        : shape === 2
          ? [[0.14, 0.16], [0.05, 0.2], [0.035, 0.46], [0.09, 0.52], [0.19, 0.64], [0.23, 0.82], [0.24, 1], [0.225, 1], [0.17, 0.68], [0, 0.56]]
          : [[0.16, 0.16], [0.09, 0.19], [0.07, 0.26], [0.24, 0.42], [0.32, 0.6], [0.33, 0.72], [0.315, 0.72], [0.2, 0.5], [0, 0.42]];
  b.turned(profile.map(([r, v]) => [r * h, v * h]), "steel", metal, [x, y, z]);
  if (shape === 0 || shape === 1)
    for (const e of [-1, 1])
      b.bent(
        [[0.2, 0.5], [0.36, 0.58], [0.4, 0.76], [0.26, shape ? 0.74 : 0.88]].map(([u, v]): Point => [x + e * u * h, y + v * h, z]),
        0.018 * h,
        "steel",
        metal,
        12,
      );
  if (shape === 1) b.turned([[0.21, 0.86], [0.12, 0.94], [0.02, 0.98], [0.03, 1.04], [0, 1.07]].map(([r, v]) => [r * h, v * h]), "steel", metal, [x, y, z]);
}

function chair(b: Bench, x: number, z: number, yaw: number) {
  // A shell seat on four thin legs. It faces the table.
  const [sin, cos] = [Math.sin(yaw), Math.cos(yaw)],
    at = (u: number, y: number, v: number): Point => [x + u * cos + v * sin, y, z - u * sin + v * cos];
  for (const e of [-1, 1])
    for (const k of [-1, 1]) b.s.pipe(at(e * 0.21, 0, k * 0.2), at(e * 0.16, 0.43, k * 0.14), 0.011, b.wood);
  b.soft([0.44, 0.05, 0.42], b.cloth, b.shade(b.tint, 0.85), at(0, 0.445, 0), [0, yaw, 0], 0.022);
  pillow(b, [0.4, 0.045, 0.38], b.tint, at(0, 0.465, 0.01), [0, yaw, 0]);
  const back = new T.CylinderGeometry(0.27, 0.23, 0.34, b.fine ? 20 : 8, 1, true, Math.PI - 0.95, 1.9),
    inside = back.clone();
  inside.scale(0.94, 1, 0.94);
  const { index, attributes } = inside;
  for (let i = 0; i < index!.count; i += 3) {
    const a = index!.getX(i);
    index!.setX(i, index!.getX(i + 2));
    index!.setX(i + 2, a);
  }
  for (let i = 0; i < attributes.normal.count; i++) attributes.normal.setXYZ(i, -attributes.normal.getX(i), 0, -attributes.normal.getZ(i));
  for (const face of [back, inside]) {
    (face.attributes.uv as T.BufferAttribute).applyMatrix3(new T.Matrix3().makeScale(0.5, 0.34));
    b.add(face, b.cloth, b.tint, at(0, 0.67, 0.05), [0, yaw, 0]);
  }
}

/** The things that lie on a dining table. */
function laid(b: Bench, y: number, seats: Point[]) {
  b.s.noShadow(() => {
    for (const [x, , z] of seats) {
      b.turned([[0, 0], [0.08, 0], [0.13, 0.014], [0.125, 0.016], [0.07, 0.006], [0, 0.006]], "paint", 0xf1efe8, [x, y, z]);
      b.turned([[0, 0], [0.03, 0], [0.036, 0.09], [0.033, 0.09], [0.028, 0.006], [0, 0.006]], "paint", 0xcfdcdc, [x + 0.17, y, z * 0.86]);
    }
  });
  b.turned([[0, 0], [0.045, 0], [0.075, 0.08], [0.05, 0.19], [0.028, 0.24], [0.033, 0.26], [0.02, 0.24], [0, 0.2]], "paint", 0xe9e4d8, [0, y, 0]);
  for (let i = 0; i < 7; i++) {
    const a = i * 2.4,
      tip: Point = [Math.cos(a) * (0.08 + b.luck() * 0.07), y + 0.42 + b.luck() * 0.12, Math.sin(a) * (0.08 + b.luck() * 0.07)];
    b.bent([[0, y + 0.22, 0], [tip[0] * 0.4, y + 0.34, tip[2] * 0.4], tip], 0.0025, "paint", leaf[2], 6);
    leafAt(b, tip, a, 0.6, 0.05, 0.11, leaf[i % 4]);
  }
}

/** One leaf: `yaw` is the way it points, `rise` how steep. */
function leafAt(b: Bench, [x, y, z]: Point, yaw: number, rise: number, width: number, length: number, colour: number) {
  const shape = new T.SphereGeometry(1, 8, 5).scale(width, 0.006, length).translate(0, 0, length * 0.9);
  const { position } = shape.attributes;
  // The tip hangs down, and the sides fold up.
  for (let i = 0; i < position.count; i++) {
    const [u, v] = [position.getX(i) / width, position.getZ(i) / length / 1.9];
    position.setY(i, position.getY(i) + Math.abs(u) * width * 0.35 - v * v * length * 0.55);
  }
  shape.computeVertexNormals();
  b.add(shape, "paint", b.shade(colour, 0.8 + b.luck() * 0.4), [x, y, z], [-rise, yaw, 0]);
}

function pot(b: Bench, r: number, h: number) {
  b.turned([[0, 0], [r * 0.74, 0], [r, h], [r * 0.9, h], [r * 0.86, h - 0.05], [0, h - 0.05]], b.grain === "timber" ? "render" : b.grain, b.wood, [0, 0, 0]);
  b.turned([[0, 0], [r * 0.88, 0], [r * 0.5, 0.012], [0, 0.014]], "soil", 0x3b2c20, [0, h - 0.05, 0]);
}

function frame(b: Bench, width: number, height: number, bar = 0.035, deep = 0.03) {
  const { box, use } = b.s;
  use(b.grain);
  for (const e of [-1, 1]) {
    box(0, height / 2 + e * (height / 2 - bar / 2), deep / 2, width, bar, deep, b.wood);
    box(e * (width / 2 - bar / 2), height / 2, deep / 2, bar, height - 2 * bar, deep, b.wood);
  }
}

/** A lamp shade that glows, and the light that leaves it above and below. */
function shade(b: Bench, [x, y, z]: Point, low: number, high: number, tall: number, colour: T.ColorRepresentation, power: number) {
  const lit = b.evening ? 0.42 : 0;
  b.turned([[low, 0], [high, tall], [high - 0.004, tall], [low - 0.004, 0]], "fabric", lit ? new T.Color(colour).lerp(new T.Color(0xffc98a), 0.55) : colour, [x, y, z], undefined, lit);
  b.shine([x, y - 0.01, z], [0, -1, 0], power, undefined, 0.05);
  b.shine([x, y + tall + 0.01, z], [0, 1, 0], power * 0.7, undefined, 0.05);
  // Some of it comes through the cloth.
  for (const a of [0, 1, 2]) {
    const [u, v] = [Math.sin(a * 2.094 + 0.5), Math.cos(a * 2.094 + 0.5)];
    b.shine([x + u * (low + 0.02), y + tall / 2, z + v * (low + 0.02)], [u, 0, v], power * 0.16, undefined, 0.06);
  }
}

/** Two teams in their shape, for a screen. */
function match(g: CanvasRenderingContext2D, w: number, h: number, kit: string, luck: () => number) {
  for (let i = 0; i < 12; i++) {
    g.fillStyle = i % 2 ? "#2f7d3c" : "#388a45";
    g.fillRect((i * w) / 12, 0, w / 12 + 1, h);
  }
  pitch(g, w * 0.05, h * 0.09, w * 0.9, h * 0.82, "rgba(255,255,255,.85)");
  const lines = [[0.06, 1], [0.24, 4], [0.42, 3], [0.56, 3]];
  for (const side of [0, 1])
    for (const [at, n] of lines)
      for (let i = 0; i < n; i++) {
        const u = side ? 1 - at : at + 0.03;
        g.fillStyle = side ? "#f4f1e6" : kit;
        g.beginPath();
        g.arc(w * (u + (luck() - 0.5) * 0.06), h * ((i + 0.5) / n + (luck() - 0.5) * 0.08) * 0.8 + h * 0.1, w / 75, 0, 7);
        g.fill();
      }
}

/** Shelves with a back, for the bookcase and the cabinet. */
function shelves(b: Bench, width: number, height: number, depth: number, count: number, foot: number) {
  const { box, use } = b.s;
  use(b.grain);
  for (const e of [-1, 1]) box(e * (width / 2 - 0.0125), foot + (height - foot) / 2, 0, 0.025, height - foot, depth, b.wood);
  box(0, foot + (height - foot) / 2, -depth / 2 + 0.006, width - 0.05, height - foot, 0.012, b.shade(b.wood, 0.82));
  const gap = (height - foot - 0.025) / count;
  for (let i = 0; i <= count; i++) box(0, foot + 0.0125 + i * gap, 0.004, width - 0.05, 0.025, depth - 0.012, b.wood);
  return Array.from({ length: count }, (_, i) => foot + 0.025 + i * gap);
}

function handles(b: Bench, xs: number[], y: number, z: number, long = 0.12, upright = false) {
  b.s.near(() => {
    b.s.use("steel");
    for (const x of xs) b.s.box(x, y, z, upright ? 0.01 : long, upright ? long : 0.01, 0.018, b.tone > 3 ? dark : 0xb08d4a);
  });
}

function seatBase(b: Bench, width: number, depth: number, x = 0, z = 0) {
  b.soft([width, 0.17, depth], b.cloth, b.shade(b.tint, 0.92), [x, 0.215, z], undefined, 0.03);
}

export const builders: Record<KindId, Build> = {
  ...officeBuilders,
  sofa(b) {
    const { tint, cloth } = b;
    b.legs(0.95, 0.34, 0.14, 0.02, 0.1);
    seatBase(b, 2.12, 0.86, 0, 0.01);
    for (const e of [-1, 1]) {
      b.soft([0.19, 0.44, 0.9], cloth, tint, [e * 0.995, 0.37, 0.015], undefined, 0.06);
      pillow(b, [0.89, 0.17, 0.68], tint, [e * 0.447, 0.295, 0.12]);
      b.soft([0.88, 0.42, 0.17], cloth, tint, [e * 0.447, 0.62, -0.24], [-0.2, 0, 0], 0.075);
    }
    b.soft([1.86, 0.5, 0.17], cloth, b.shade(tint, 0.95), [0, 0.52, -0.38], [-0.06, 0, 0], 0.06);
    scatter(b, b.shade(tint, 1.35), [-0.68, 0.66, -0.06], 0.25);
    scatter(b, cloths[6].colour!, [0.7, 0.65, -0.07], -0.3, 0.4);
    // A blanket over one arm
    b.soft([0.23, 0.02, 0.42], "fabric", paper, [0.995, 0.6, 0.1], [0, 0, 0], 0.01);
    for (const e of [-1, 1]) b.soft([0.018, e < 0 ? 0.2 : 0.3, 0.42], "fabric", paper, [0.995 + e * 0.108, e < 0 ? 0.51 : 0.46, 0.1], [0, 0, 0], 0.008);
  },
  corner_sofa(b) {
    const { tint, cloth } = b;
    // The long part lies along the back, and the chaise comes forward on the left.
    for (const [x, z] of [[-1.28, -0.75], [1.28, -0.75], [1.28, 0], [-1.28, 0.74], [-0.5, 0.74]]) b.rod(0.018, 0.13, b.grain, b.wood, [x, 0, z]);
    seatBase(b, 2.72, 0.9, 0, -0.39);
    seatBase(b, 0.96, 0.86, -0.88, 0.41);
    b.soft([0.2, 0.42, 0.9], cloth, tint, [1.265, 0.36, -0.39], undefined, 0.06);
    b.soft([0.2, 0.42, 1.66], cloth, tint, [-1.265, 0.36, 0], undefined, 0.06);
    b.soft([2.72, 0.5, 0.18], cloth, b.shade(tint, 0.95), [0, 0.5, -0.755], [-0.05, 0, 0], 0.06);
    pillow(b, [0.82, 0.17, 1.42], tint, [-0.75, 0.295, 0.1]);
    for (const x of [0.02, 0.72]) pillow(b, [0.7, 0.17, 0.7], tint, [x + 0.045, 0.295, -0.27]);
    for (const x of [-0.75, 0.045, 0.785]) b.soft([0.72, 0.42, 0.17], cloth, tint, [x, 0.62, -0.62], [-0.2, 0, 0], 0.075);
    scatter(b, paper, [-0.95, 0.66, -0.42], 0.3);
    scatter(b, cloths[5].colour!, [-0.6, 0.64, -0.37], 0.05, 0.4);
    scatter(b, b.shade(tint, 0.6), [0.98, 0.65, -0.43], -0.35, 0.42);
    b.soft([0.6, 0.025, 0.5], "fabric", 0x8f7b66, [-0.75, 0.485, 0.52], [0, 0.06, 0], 0.012);
  },
  armchair(b) {
    const { tint, cloth } = b;
    b.legs(0.29, 0.29, 0.2, 0.019, 0.16);
    b.soft([0.74, 0.14, 0.74], cloth, b.shade(tint, 0.92), [0, 0.265, 0.02], undefined, 0.05);
    for (const e of [-1, 1]) b.soft([0.13, 0.36, 0.7], cloth, tint, [e * 0.355, 0.41, 0.03], [0, 0, -e * 0.08], 0.06);
    b.soft([0.72, 0.6, 0.15], cloth, tint, [0, 0.53, -0.32], [-0.2, 0, 0], 0.07);
    pillow(b, [0.56, 0.15, 0.62], tint, [0, 0.32, 0.08]);
    scatter(b, paper, [0.03, 0.62, -0.15], 0.1, 0.36);
  },
  lounge_chair(b) {
    const { tint, wood, grain, cloth } = b;
    // Bent shells with leather cushions on a star foot
    for (let i = 0; i < 5; i++) {
      const a = (i / 5) * Math.PI * 2;
      b.s.pipe([0, 0.075, 0.02], [Math.sin(a) * 0.3, 0.02, 0.02 + Math.cos(a) * 0.3], 0.014, 0xa9aeb1);
    }
    b.rod(0.025, 0.24, "steel", 0x2a2c30, [0, 0.06, 0.02]);
    const shell = (size: Point, at: Point, tilt: number) => {
      b.soft([size[0], 0.03, size[2]], grain, wood, at, [tilt, 0, 0], 0.014);
      const [sin, cos] = [Math.sin(tilt), Math.cos(tilt)];
      b.add(cushion(size[0] - 0.05, 0.1, size[2] - 0.05, b.fine, 2), cloth, tint, [at[0], at[1] + 0.016 * cos, at[2] + 0.016 * sin], [tilt, 0, 0]);
    };
    shell([0.7, 0, 0.62], [0, 0.33, 0.08], -0.16);
    shell([0.68, 0, 0.4], [0, 0.5, -0.29], 1.18);
    shell([0.62, 0, 0.27], [0, 0.75, -0.385], 1.3);
    for (const e of [-1, 1]) {
      b.soft([0.07, 0.05, 0.42], cloth, tint, [e * 0.375, 0.53, 0.0], [-0.06, 0, 0], 0.024);
      b.s.pipe([e * 0.36, 0.34, 0.02], [e * 0.375, 0.51, 0], 0.011, 0xa9aeb1);
    }
  },
  pouffe(b) {
    b.turned([[0, 0], [0.2, 0], [0.255, 0.05], [0.27, 0.18], [0.255, 0.31], [0.2, 0.37], [0, 0.39]], b.cloth, b.tint, [0, 0, 0]);
    b.s.near(() => {
      for (let i = 0; i < 10; i++) {
        const a = (i / 10) * Math.PI * 2;
        b.bent([[0.2, 0.004], [0.257, 0.05], [0.272, 0.18], [0.257, 0.31], [0.2, 0.372], [0.03, 0.392]].map(([r, y]): Point => [Math.sin(a) * r, y, Math.cos(a) * r]), 0.003, "fabric", b.shade(b.tint, 0.6), 14);
      }
    });
  },
  coffee_table(b) {
    b.legs(0.42, 0.18, 0.33, 0.021, 0.14);
    b.soft([1.2, 0.035, 0.65], b.grain, b.wood, [0, 0.352, 0], undefined, 0.016);
    b.soft([0.96, 0.016, 0.44], b.grain, b.shade(b.wood, 0.9), [0, 0.16, 0], undefined, 0.007);
    // Books, a bowl and the remote control
    b.s.use("paint");
    [0x2c4a6b, 0xe4ddcd, 0x9c3b2e].forEach((c, i) => b.s.box(-0.3, 0.385 + i * 0.024, 0.02, 0.27 - i * 0.02, 0.022, 0.2 - i * 0.012, c, 0.12 * i));
    b.turned([[0, 0], [0.05, 0], [0.13, 0.055], [0.124, 0.057], [0.05, 0.01], [0, 0.01]], "paint", 0x54666b, [0.28, 0.37, 0.06]);
    b.s.near(() => b.s.box(0.06, 0.378, -0.14, 0.045, 0.014, 0.16, dark, 0.5));
    books(b, -0.4, 0.05, 0.168, 0, 0.12, 0.24);
  },
  round_table(b) {
    b.turned([[0, 0], [0.42, 0], [0.425, 0.012], [0.42, 0.026], [0, 0.026]], b.grain, b.wood, [0, 0.334, 0]);
    for (let i = 0; i < 3; i++) {
      const a = (i / 3) * Math.PI * 2 + 0.4;
      b.bent([[0, 0.334, 0], [Math.sin(a) * 0.12, 0.2, Math.cos(a) * 0.12], [Math.sin(a) * 0.33, 0.012, Math.cos(a) * 0.33]], 0.014, "paint", dark);
    }
    b.s.use("paint");
    b.s.box(-0.1, 0.371, 0.08, 0.26, 0.022, 0.2, 0x3f5f4a, 0.3);
    b.s.box(-0.1, 0.392, 0.08, 0.22, 0.018, 0.17, 0xd0b27a, 0.45);
    b.turned([[0, 0], [0.035, 0], [0.04, 0.085], [0.036, 0.085], [0.031, 0.008], [0, 0.008]], "paint", paper, [0.18, 0.36, -0.08]);
  },
  side_table(b) {
    b.turned([[0, 0], [0.215, 0], [0.22, 0.01], [0.215, 0.02], [0, 0.02]], b.grain, b.wood, [0, 0.5, 0]);
    b.rod(0.013, 0.49, "steel", dark, [0, 0.012, 0]);
    b.turned([[0, 0], [0.15, 0], [0.145, 0.014], [0, 0.018]], "steel", dark, [0, 0, 0]);
    b.turned([[0, 0], [0.035, 0], [0.04, 0.085], [0.036, 0.085], [0.031, 0.008], [0, 0.008]], "paint", 0x9c3b2e, [0.07, 0.52, 0.05]);
    b.s.use("paint");
    b.s.box(-0.06, 0.53, -0.04, 0.2, 0.02, 0.15, 0x2c4a6b, 0.4);
  },
  dining_table(b) {
    b.soft([1.9, 0.045, 0.92], b.grain, b.wood, [0, 0.735, 0], undefined, 0.018);
    b.legs(0.76, 0.3, 0.715, 0.03, 0.1);
    b.s.use(b.grain);
    for (const e of [-1, 1]) b.s.box(0, 0.68, e * 0.32, 1.5, 0.06, 0.022, b.shade(b.wood, 0.9));
    const seats: Point[] = [];
    for (const x of [-0.6, 0, 0.6])
      for (const e of [-1, 1]) {
        chair(b, x + (b.luck() - 0.5) * 0.05, e * 0.66, e > 0 ? Math.PI : 0);
        seats.push([x, 0, e * 0.3]);
      }
    laid(b, 0.758, seats);
  },
  round_dining(b) {
    b.turned([[0, 0], [0.52, 0], [0.535, 0.016], [0.525, 0.034], [0, 0.034]], b.grain, b.wood, [0, 0.72, 0]);
    b.turned([[0, 0], [0.28, 0], [0.26, 0.02], [0.07, 0.05], [0.045, 0.2], [0.05, 0.6], [0.16, 0.72], [0, 0.72]], b.grain, b.wood, [0, 0, 0]);
    const seats: Point[] = [];
    for (let i = 0; i < 4; i++) {
      const a = (i / 4) * Math.PI * 2 + 0.785;
      chair(b, Math.sin(a) * 0.63, Math.cos(a) * 0.63, a + Math.PI);
      seats.push([Math.sin(a) * 0.33, 0, Math.cos(a) * 0.33]);
    }
    laid(b, 0.755, seats);
  },
  desk(b) {
    const { box, use, pipe } = b.s,
      z = -0.32;
    b.soft([1.5, 0.035, 0.7], b.grain, b.wood, [0, 0.725, z], undefined, 0.012);
    for (const e of [-1, 1]) {
      for (const k of [-1, 1]) pipe([e * 0.68, 0, z + k * 0.28], [e * 0.68, 0.71, z + k * 0.28], 0.016, dark);
      pipe([e * 0.68, 0.02, z - 0.28], [e * 0.68, 0.02, z + 0.28], 0.014, dark);
    }
    use(b.grain);
    box(0.5, 0.6, z, 0.36, 0.18, 0.56, b.wood);
    handles(b, [0.5], 0.6, z + 0.285);
    // Two screens: the last match, and a board with names
    for (const e of [-1, 1]) {
      const [x, yaw] = [e * 0.33 - 0.08, -e * 0.2];
      use("paint");
      box(x, 1.05, z - 0.16, 0.6, 0.35, 0.02, dark, yaw);
      b.rod(0.014, 0.2, "steel", 0x3a3d41, [x, 0.745, z - 0.19]);
      b.soft([0.22, 0.012, 0.15], "steel", 0x3a3d41, [x, 0.748, z - 0.18], [0, yaw, 0], 0.005);
      const luck = b.luck;
      b.picture(
        384,
        224,
        (g) => {
          if (e < 0) return match(g, 384, 224, b.home.kit.primary, luck);
          g.fillStyle = "#101a26";
          g.fillRect(0, 0, 384, 224);
          g.fillStyle = "#e9eef2";
          g.font = "bold 17px sans-serif";
          g.fillText(b.home.club.slice(0, 26), 16, 28);
          for (let i = 0; i < 9; i++) {
            g.fillStyle = i % 2 ? "#16283a" : "#132231";
            g.fillRect(12, 42 + i * 19, 360, 17);
            g.fillStyle = "#5f7a92";
            g.fillRect(20, 48 + i * 19, 60 + luck() * 70, 5);
            g.fillStyle = ["#43b581", "#e0b13f", "#d9603b"][Math.floor(luck() * 3)];
            g.fillRect(190, 48 + i * 19, 40 + luck() * 130, 5);
          }
        },
        [0.57, 0.32],
        [x + Math.sin(yaw) * 0.0115, 1.05, z - 0.16 + Math.cos(yaw) * 0.0115],
        [0, yaw, 0],
        0.7,
      );
      b.shine([x + Math.sin(yaw) * 0.03, 1.05, z - 0.13], [Math.sin(yaw), 0, Math.cos(yaw)], 0.16, 0xbcd6ff, 0.15);
    }
    b.s.near(() => {
      use("paint");
      box(-0.02, 0.75, z + 0.13, 0.42, 0.014, 0.13, 0x2b2e33);
      box(0.3, 0.752, z + 0.14, 0.06, 0.018, 0.1, 0x2b2e33, 0.1);
    });
    b.turned([[0, 0], [0.035, 0], [0.04, 0.085], [0.036, 0.085], [0.031, 0.008], [0, 0.008]], "paint", b.home.kit.primary, [-0.55, 0.743, z + 0.12]);
    use("paint");
    for (const [i, c] of [0xeae6dc, 0xd8d2c4].entries()) box(0.58, 0.747 + i * 0.004, z + 0.1, 0.21, 0.004, 0.297, c, 0.1 + i * 0.1);
    // Chair
    for (let i = 0; i < 5; i++) {
      const a = (i / 5) * Math.PI * 2;
      pipe([0, 0.085, 0.28], [Math.sin(a) * 0.27, 0.06, 0.28 + Math.cos(a) * 0.27], 0.015, dark);
      b.rod(0.025, 0.05, "rubber", 0x101113, [Math.sin(a) * 0.27, 0, 0.28 + Math.cos(a) * 0.27]);
    }
    b.rod(0.025, 0.34, "steel", 0x55595d, [0, 0.08, 0.28]);
    b.soft([0.5, 0.05, 0.48], b.cloth, b.shade(b.tint, 0.8), [0, 0.44, 0.28], undefined, 0.022);
    pillow(b, [0.48, 0.07, 0.46], b.tint, [0, 0.455, 0.28]);
    b.soft([0.46, 0.56, 0.06], b.cloth, b.tint, [0, 0.84, 0.54], [0.12, 0, 0], 0.028);
    pipe([0, 0.44, 0.48], [0, 0.66, 0.565], 0.018, dark);
    for (const e of [-1, 1]) {
      b.soft([0.06, 0.03, 0.26], "rubber", dark, [e * 0.29, 0.66, 0.3], undefined, 0.012);
      pipe([e * 0.25, 0.45, 0.32], [e * 0.29, 0.65, 0.32], 0.012, dark);
    }
  },
  tv(b) {
    const { box, use } = b.s;
    use(b.grain);
    box(0, 0.29, 0, 1.88, 0.34, 0.42, b.wood);
    b.s.noShadow(() => {
      for (const x of [-0.625, 0, 0.625]) box(x, 0.29, 0.212, 0.612, 0.31, 0.012, b.shade(b.wood, 0.95));
    });
    handles(b, [-0.625, 0, 0.625], 0.41, 0.222);
    b.legs(0.8, 0.13, 0.12, 0.016, 0.1, "steel", dark);
    use("paint");
    box(0, 0.94, -0.1, 1.46, 0.84, 0.03, 0x0c0d0f);
    b.soft([0.5, 0.012, 0.22], "steel", 0x2a2c30, [0, 0.467, -0.08], undefined, 0.005);
    box(0, 0.5, -0.1, 0.12, 0.08, 0.03, 0x15171a);
    if (b.evening) {
      const luck = b.luck;
      b.picture(
        640,
        360,
        (g) => {
          match(g, 640, 360, b.home.kit.primary, luck);
          g.fillStyle = "rgba(10,16,26,.88)";
          g.fillRect(20, 16, 214, 30);
          g.fillStyle = "#fff";
          g.font = "bold 18px sans-serif";
          g.fillText("HOME 2 - 1 AWAY  67'", 30, 38);
        },
        [1.42, 0.8],
        [0, 0.94, -0.084],
        undefined,
        0.85,
      );
      b.shine([0, 0.94, -0.05], [0, 0, 1], 0.9, 0xb8e0c0, 1.1);
    } else {
      use("glass");
      box(0, 0.94, -0.0845, 1.42, 0.8, 0.002, 0x0b0d10);
    }
    // A long speaker, and what lives beside every television
    b.soft([0.8, 0.055, 0.08], "fabric", 0x222428, [0, 0.49, 0.1], undefined, 0.02);
    ball(b, [0.74, 0.57, 0.04], 0.11, b.home.kit.primary);
    books(b, -0.86, -0.62, 0.46, 0, 0.2, 0.15);
  },
  sideboard(b) {
    const { box, use } = b.s;
    use(b.grain);
    box(0, 0.45, 0, 1.58, 0.58, 0.42, b.wood);
    b.s.noShadow(() => {
      for (const x of [-0.53, 0, 0.53]) box(x, 0.45, 0.212, 0.51, 0.55, 0.012, b.shade(b.wood, 0.95));
    });
    handles(b, [-0.33, 0.2, 0.33], 0.5, 0.222, 0.16, true);
    b.legs(0.62, 0.12, 0.16, 0.018, 0.12);
    b.turned([[0, 0], [0.08, 0], [0.09, 0.02], [0.06, 0.14], [0.02, 0.22], [0.02, 0.26], [0, 0.26]], "paint", 0x54666b, [-0.5, 0.74, 0]);
    shade(b, [-0.5, 0.98, 0], 0.15, 0.11, 0.18, paper, 0.7);
    books(b, 0.1, 0.42, 0.74, -0.03, 0.24, 0.17);
    b.turned([[0, 0], [0.06, 0], [0.14, 0.05], [0.134, 0.052], [0.05, 0.01], [0, 0.01]], "steel", 0xb08d4a, [0.62, 0.74, 0.04]);
  },
  bookcase(b) {
    const rows = shelves(b, 1, 2, 0.34, 5, 0.06),
      cups = b.home.cups.slice(-2);
    rows.forEach((y, i) => {
      if (i === 3) {
        books(b, -0.46, -0.06, y, 0.02, 0.34, 0.24);
        if (cups[0]) cup(b, cups[0].name, [0.24, y, 0.03], 0.28);
        else ball(b, [0.24, y + 0.11, 0.03], 0.11);
      } else if (i === 1) {
        b.s.use("fabric");
        for (const e of [-1, 1]) b.soft([0.4, 0.24, 0.27], "fabric", 0xb79f7b, [e * 0.235, y + 0.125, 0.02], undefined, 0.02);
      } else {
        const cut = -0.1 + b.luck() * 0.4;
        books(b, -0.46, cut, y, 0.02, 0.34, 0.24);
        if (i % 2) books(b, cut + 0.14, 0.46, y, 0.02, 0.34, 0.24);
        else b.turned([[0, 0], [0.05, 0], [0.09, 0.09], [0.06, 0.2], [0.035, 0.22], [0.03, 0.2], [0, 0.18]], "paint", [0xc7795a, 0x54666b, paper][i % 3], [Math.min(cut + 0.2, 0.38), y, 0.03]);
      }
    });
  },
  bed(b) {
    const { tint, cloth } = b;
    b.legs(0.72, 0.9, 0.12, 0.022, 0.08);
    b.soft([1.7, 0.16, 2.02], cloth, b.shade(tint, 0.9), [0, 0.2, 0.03], undefined, 0.03);
    b.soft([1.62, 0.22, 1.94], "fabric", 0xf0ede6, [0, 0.38, 0.03], undefined, 0.07);
    // Headboard in upright channels
    const n = 8,
      wide = 1.74 / n;
    for (let i = 0; i < n; i++) b.soft([wide - 0.004, 0.98, 0.09], cloth, tint, [(i - (n - 1) / 2) * wide, 0.6, -1.005], undefined, 0.04);
    // Bedding: it hangs over both sides, and is folded back near the pillows
    const quilt = new T.PlaneGeometry(2.22, 1.5, b.fine ? 56 : 14, b.fine ? 34 : 8).rotateX(-Math.PI / 2),
      { position, uv } = quilt.attributes,
      turn = b.luck() * 6;
    for (let i = 0; i < position.count; i++) {
      const [u, v] = [position.getX(i), position.getZ(i)],
        over = Math.max(0, Math.abs(u) - 0.8),
        end = Math.max(0, v - 0.66),
        drop = Math.min(0.34, over + end),
        puff = 0.018 * Math.sin(u * 7 + turn + v * 2) + 0.014 * Math.sin(v * 9 - u * 5 + turn) + 0.012 * Math.sin((u + v) * 17);
      uv.setXY(i, u, v);
      position.setXYZ(
        i,
        Math.sign(u) * (Math.min(Math.abs(u), 0.8) + Math.min(over, 0.06) * 0.95 + (over > 0.05 ? 0.012 * Math.sin(v * 13 + turn) : 0)),
        0.545 + puff * (1 - Math.min(1, drop * 8)) - Math.max(0, drop - 0.03) * 0.92 - drop * 0.08,
        Math.min(v, 0.66 + Math.min(end, 0.05)) + 0.34,
      );
    }
    quilt.computeVertexNormals();
    b.add(quilt, "fabric", 0xe9e5da, [0, 0, 0]);
    b.soft([1.74, 0.05, 0.3], "fabric", 0xf4f1ea, [0, 0.565, -0.36], [0.03, 0, 0], 0.024);
    b.soft([1.75, 0.035, 0.5], "fabric", b.shade(tint, 1.05), [0, 0.565, 0.66], undefined, 0.016);
    for (const e of [-1, 1]) {
      b.soft([0.03, 0.26, 0.5], "fabric", b.shade(tint, 1), [e * 0.872, 0.44, 0.66], undefined, 0.012);
      pillow(b, [0.7, 0.16, 0.44], 0xf4f1ea, [e * 0.39, 0.52, -0.76], [0.42, 0, 0], "fabric");
      pillow(b, [0.64, 0.14, 0.4], b.shade(tint, 1.15), [e * 0.37, 0.56, -0.6], [0.55, 0, 0], "fabric");
    }
  },
  bedside(b) {
    const { box, use } = b.s;
    use(b.grain);
    box(0, 0.34, 0, 0.44, 0.3, 0.38, b.wood);
    b.s.noShadow(() => {
      for (const y of [0.268, 0.412]) box(0, y, 0.192, 0.42, 0.134, 0.012, b.shade(b.wood, 0.95));
    });
    handles(b, [0], 0.41, 0.202, 0.1);
    b.legs(0.15, 0.12, 0.19, 0.014, 0.12);
    b.turned([[0, 0], [0.055, 0], [0.075, 0.05], [0.05, 0.12], [0.014, 0.15], [0.012, 0.2], [0, 0.2]], "paint", 0xe9e4d8, [-0.07, 0.49, -0.04]);
    shade(b, [-0.07, 0.67, -0.04], 0.13, 0.095, 0.17, paper, 0.75);
    use("paint");
    box(0.11, 0.502, 0.06, 0.13, 0.024, 0.19, 0x2c4a6b, 0.2);
  },
  wardrobe(b) {
    const { box, use } = b.s;
    use(b.grain);
    box(0, 1.09, -0.01, 1.8, 2.12, 0.58, b.shade(b.wood, 0.9));
    use("paint");
    box(0, 0.03, -0.03, 1.74, 0.06, 0.52, dark);
    b.s.noShadow(() => {
      use(b.grain);
      for (const x of [-0.675, -0.225, 0.225, 0.675]) {
        box(x, 1.1, 0.29, 0.444, 2.06, 0.02, b.wood);
        if (b.tone !== 3) continue;
        // Painted doors have a frame.
        for (const e of [-1, 1]) {
          box(x + e * 0.187, 1.1, 0.303, 0.07, 2.06, 0.008, b.wood);
          box(x, 1.1 + e * 0.995, 0.303, 0.304, 0.07, 0.008, b.wood);
        }
      }
    });
    handles(b, [-0.49, -0.41, 0.41, 0.49], 1.05, 0.312, 0.3, true);
  },
  drawers(b) {
    const { box, use } = b.s;
    use(b.grain);
    box(0, 0.47, 0, 1.08, 0.68, 0.46, b.wood);
    b.s.noShadow(() => {
      for (let i = 0; i < 3; i++) for (const e of [-1, 1]) box(e * 0.267, 0.25 + i * 0.222, 0.232, 0.526, 0.212, 0.012, b.shade(b.wood, 0.95));
    });
    for (let i = 0; i < 3; i++) handles(b, [-0.267, 0.267], 0.29 + i * 0.222, 0.242);
    b.legs(0.42, 0.14, 0.13, 0.018, 0.1);
    b.turned([[0, 0], [0.05, 0], [0.08, 0.1], [0.04, 0.2], [0.03, 0.24], [0.036, 0.25], [0.024, 0.24], [0, 0.2]], "paint", 0xc7795a, [-0.38, 0.81, 0]);
    books(b, 0.15, 0.4, 0.81, 0, 0.22, 0.16);
  },
  fireplace(b) {
    const { box, use } = b.s,
      stone = b.grain;
    use(stone);
    for (const e of [-1, 1]) {
      box(e * 0.54, 0.5, 0, 0.26, 1, 0.34, b.wood);
      box(e * 0.54, 0.05, 0.01, 0.3, 0.1, 0.38, b.wood);
    }
    box(0, 0.88, 0, 0.82, 0.24, 0.34, b.wood);
    b.soft([1.4, 0.055, 0.42], stone, b.wood, [0, 1.03, 0], undefined, 0.012);
    use("brick");
    box(0, 0.38, -0.15, 0.82, 0.76, 0.03, 0x4a3a34);
    use("paint");
    box(0, 0.02, 0.02, 0.82, 0.04, 0.36, 0x2a2b2d);
    use("bark");
    for (const [x, y, yaw] of [[-0.1, 0.1, 0.2], [0.12, 0.1, -0.25], [0, 0.19, 0.08]]) b.s.pipe([x - Math.cos(yaw) * 0.22, y, Math.sin(yaw) * 0.12], [x + Math.cos(yaw) * 0.22, y, -Math.sin(yaw) * 0.12], 0.05, 0x4b372a);
    // Flames, brighter towards their middle
    for (let i = 0; i < 9; i++) {
      const [x, tall] = [(i - 4) * 0.062, (0.2 + b.luck() * 0.2) * (1 - Math.abs(i - 4) * 0.12)];
      b.turned([[0.004, 0], [0.036, tall * 0.25], [0.026, tall * 0.55], [0.009, tall * 0.85], [0, tall]], "paint", i % 3 ? 0xff8a2b : 0xffc452, [x, 0.13, (b.luck() - 0.5) * 0.08], [0, 0, (b.luck() - 0.5) * 0.3], 1.6);
    }
    b.shine([0, 0.3, 0.08], [0, 0.12, 1], b.evening ? 1.5 : 0.35, 0xff9a4a, 0.12, true);
    b.turned([[0, 0], [0.05, 0], [0.085, 0.1], [0.05, 0.2], [0.03, 0.24], [0, 0.22]], "paint", 0x54666b, [-0.52, 1.058, 0]);
    const last = b.home.cups[b.home.cups.length - 1];
    if (last) cup(b, last.name, [0.44, 1.058, 0], 0.3);
    else books(b, 0.3, 0.55, 1.058, 0, 0.2, 0.14);
  },
  floor_lamp(b) {
    b.turned([[0, 0], [0.15, 0], [0.145, 0.018], [0.02, 0.028], [0, 0.03]], b.grain, b.wood, [0, 0, 0]);
    b.rod(0.011, 1.32, b.grain, b.wood, [0, 0.02, 0]);
    shade(b, [0, 1.3, 0], 0.22, 0.17, 0.3, b.tint, 1.7);
  },
  arc_lamp(b) {
    b.soft([0.36, 0.06, 0.36], "paint", 0xd8d6d0, [0, 0.03, 0], undefined, 0.02);
    b.bent([[0, 0.05, 0], [0, 1.05, -0.05], [0, 1.78, 0.28], [0, 2, 0.85], [0, 1.86, 1.35]], 0.013, b.grain, b.wood, 44);
    b.turned([[0.17, 0], [0.165, 0.06], [0.11, 0.13], [0.03, 0.165], [0, 0.17], [0, 0.16], [0.1, 0.122], [0.157, 0.058], [0.164, 0]], b.grain, b.wood, [0, 1.7, 1.35]);
    b.add(new T.SphereGeometry(0.055, 14, 10), "paint", 0xffe2b4, [0, 1.75, 1.35], undefined, b.evening ? 1.2 : 0);
    b.shine([0, 1.7, 1.35], [0, -1, 0], 2.3, undefined, 0.06);
  },
  pendant(b) {
    const drop = Math.min(1.05, b.height - 1.7);
    b.rod(0.05, 0.02, b.grain, b.wood, [0, -0.02, 0]);
    b.s.pipe([0, -drop + 0.28, 0], [0, 0, 0], 0.003, dark);
    b.turned([[0.235, 0], [0.23, 0.05], [0.15, 0.17], [0.045, 0.24], [0.03, 0.28], [0, 0.28], [0, 0.23], [0.14, 0.155], [0.222, 0.046], [0.228, 0]], b.grain, b.wood, [0, -drop, 0]);
    b.add(new T.SphereGeometry(0.05, 14, 10), "paint", 0xffe2b4, [0, -drop + 0.07, 0], undefined, b.evening ? 1.2 : 0);
    b.shine([0, -drop + 0.02, 0], [0, -1, 0], 2, undefined, 0.06);
  },
  spots(b) {
    b.s.use("paint");
    b.s.box(0, -0.015, 0, 1.2, 0.03, 0.035, b.wood);
    for (const x of [-0.45, 0, 0.45]) {
      const lean = x * 0.5;
      b.rod(0.036, 0.11, b.grain, b.wood, [x + lean * 0.06, -0.15, 0], [0, 0, -lean * 0.6]);
      b.turned([[0, 0], [0.03, 0], [0, 0.002]], "paint", 0xffe9c8, [x, -0.153, 0], undefined, b.evening ? 1.3 : 0);
      b.shine([x, -0.16, 0], [lean * 0.5, -1, 0], 1, 0xffe2bd, 0.012);
    }
  },
  trophy_cabinet(b) {
    const { box, use } = b.s,
      rows = shelves(b, 1.5, 2.05, 0.42, 4, 0.3),
      cups = [...b.home.cups].reverse();
    use(b.grain);
    box(0, 0.16, -0.005, 1.5, 0.28, 0.41, b.wood);
    b.s.noShadow(() => {
      for (const e of [-1, 1]) box(e * 0.372, 0.16, 0.204, 0.736, 0.262, 0.012, b.shade(b.wood, 0.95));
    });
    handles(b, [-0.372, 0.372], 0.24, 0.214);
    // Newest first, from the shelf at eye level
    const order = [2, 3, 1, 0],
      each = cups.length > 12 ? 5 : 3;
    order.forEach((row, k) => {
      const own = cups.slice(k * each, (k + 1) * each),
        y = rows[row];
      own.forEach((c, i) => {
        const x = (i - (own.length - 1) / 2) * (1.36 / each);
        cup(b, c.name, [x, y, -0.02], k ? 0.27 : 0.32);
        const plate = Math.min(0.24, 1.2 / each);
        b.picture(
          256,
          64,
          (g) => {
            g.fillStyle = "#c9a55a";
            g.fillRect(0, 0, 256, 64);
            g.fillStyle = "#241c0c";
            g.textAlign = "center";
            g.font = "bold 21px sans-serif";
            g.fillText(c.name, 128, 28, 244);
            g.font = "bold 22px sans-serif";
            g.fillText(String(c.year), 128, 54);
          },
          [plate, plate / 4],
          [x, y + 0.03, 0.16],
          [-0.35, 0, 0],
        );
      });
      if (own.length) return;
      // Until there is something to show
      if (row === 2) ball(b, [0, y + 0.11, -0.02], 0.11, b.home.kit.primary);
      if (row === 1) {
        for (const [x, c] of [[-0.42, 0], [0.4, 1]] as const) books(b, x - 0.12, x + 0.16, y, -0.03, 0.26, 0.2 + c * 0.01);
        b.turned([[0, 0], [0.05, 0], [0.09, 0.09], [0.05, 0.2], [0, 0.2]], "paint", 0x54666b, [0.02, y, -0.02]);
      }
      if (row === 3) for (const x of [-0.35, 0.35]) b.soft([0.24, 0.17, 0.02], "paint", x < 0 ? b.home.kit.primary : b.home.kit.secondary, [x, y + 0.1, -0.08], [-0.2, 0, 0], 0.004);
    });
    // Lit shelves behind a frame. Glass would only hide what stands there.
    b.s.noShadow(() => {
      for (const y of [...rows.slice(1), 2.05]) {
        b.s.lamp(b.evening ? 1 : 0.35, 0, y - 0.029, 0.17, 1.4, 0.006, 0.012, 0xffe6c4);
        for (const x of [-0.45, 0, 0.45]) b.shine([x, y - 0.036, 0.165], [0, -0.75, -0.66], b.evening ? 0.12 : 0.05, 0xffe6c4, 0.012, true);
      }
      use(b.grain);
      for (const x of [-0.736, 0, 0.736]) box(x, 1.18, 0.212, x ? 0.028 : 0.02, 1.73, 0.014, b.wood);
    });
  },
  tactics_board(b) {
    const { pipe } = b.s;
    for (const e of [-1, 1]) pipe([e * 0.5, 0, 0.2], [e * 0.36, 1.84, -0.12], 0.018, b.wood);
    pipe([0, 0, -0.27], [0, 1.75, -0.13], 0.018, b.wood);
    b.soft([1.2, 0.03, 0.07], b.grain, b.wood, [0, 0.83, 0.075], undefined, 0.01);
    const tilt = -0.172,
      { luck } = b,
      { primary } = b.home.kit;
    b.soft([1.26, 0.86, 0.025], "paint", 0x2b2e33, [0, 1.28, 0.005], [tilt, 0, 0], 0.01);
    b.picture(
      768,
      512,
      (g) => {
        g.fillStyle = "#1f7a52";
        g.fillRect(0, 0, 768, 512);
        pitch(g, 30, 26, 708, 460, "#e9ece4");
        const spots = [[0.07, 0.5], [0.22, 0.14], [0.19, 0.38], [0.19, 0.62], [0.22, 0.86], [0.37, 0.5], [0.44, 0.28], [0.44, 0.72], [0.62, 0.16], [0.66, 0.5], [0.62, 0.84]];
        for (const [u, v] of spots) {
          g.fillStyle = primary;
          g.beginPath();
          g.arc(30 + u * 708, 26 + v * 460 + (luck() - 0.5) * 16, 15, 0, 7);
          g.fill();
          g.strokeStyle = "#fff";
          g.lineWidth = 3;
          g.stroke();
        }
        g.strokeStyle = "#ffe169";
        g.lineWidth = 5;
        g.setLineDash([14, 10]);
        for (const [a, c, d, e] of [[0.44, 0.28, 0.74, 0.36], [0.62, 0.84, 0.86, 0.62], [0.22, 0.14, 0.56, 0.08]]) {
          g.beginPath();
          g.moveTo(30 + a * 708, 26 + c * 460);
          g.quadraticCurveTo(30 + ((a + d) / 2) * 708, 26 + (c - 0.12) * 460, 30 + d * 708, 26 + e * 460);
          g.stroke();
        }
      },
      [1.2, 0.8],
      [0, 1.28 + 0.0135 * Math.sin(-tilt), 0.005 + 0.0135 * Math.cos(tilt)],
      [tilt, 0, 0],
    );
  },
  table_football(b) {
    const { box, use, pipe } = b.s,
      { primary } = b.home.kit;
    use(b.grain);
    for (const e of [-1, 1]) {
      box(0, 0.76, e * 0.37, 1.4, 0.24, 0.03, b.wood);
      box(e * 0.685, 0.76, 0, 0.03, 0.24, 0.71, b.wood);
      for (const k of [-1, 1]) box(e * 0.6, 0.33, k * 0.29, 0.09, 0.66, 0.09, b.wood);
    }
    box(0, 0.66, 0, 1.34, 0.04, 0.71, b.shade(b.wood, 0.7));
    b.picture(512, 270, (g) => {
      g.fillStyle = "#2f7d3c";
      g.fillRect(0, 0, 512, 270);
      pitch(g, 8, 8, 496, 254, "#e9ece4");
    }, [1.34, 0.71], [0, 0.682, 0], [-Math.PI / 2, 0, 0]);
    // Eight bars: keeper, two, five and three, for each side
    [[1, 0], [2, 0], [3, 1], [5, 0], [5, 1], [3, 0], [2, 1], [1, 1]].forEach(([n, team], i) => {
      const x = (i - 3.5) * 0.158,
        side = team ? -1 : 1;
      pipe([x, 0.82, -0.52], [x, 0.82, 0.52], 0.007, 0xc2c8ca);
      b.rod(0.016, 0.11, "rubber", dark, [x, 0.82, side * 0.46], [side * (Math.PI / 2), 0, 0]);
      for (let k = 0; k < n; k++) {
        const z = (k - (n - 1) / 2) * (0.62 / Math.max(n, 2.2)),
          shirtColour = team ? 0xf0ede4 : primary;
        b.soft([0.028, 0.055, 0.045], "paint", shirtColour, [x, 0.82, z], undefined, 0.01);
        b.soft([0.02, 0.06, 0.034], "paint", dark, [x, 0.764, z], undefined, 0.008);
        b.add(new T.SphereGeometry(0.015, 8, 6), "paint", 0xd9b08c, [x, 0.862, z]);
      }
    });
    b.add(new T.SphereGeometry(0.017, 12, 8), "paint", 0xf4f1e6, [0.08, 0.7, 0.06]);
  },
  pool_table(b) {
    const { box, use } = b.s;
    use(b.grain);
    for (const e of [-1, 1]) {
      box(0, 0.76, e * 0.64, 2.5, 0.12, 0.12, b.wood);
      box(e * 1.19, 0.76, 0, 0.12, 0.12, 1.16, b.wood);
      for (const k of [-1, 1]) {
        b.turned([[0, 0], [0.06, 0], [0.045, 0.06], [0.075, 0.2], [0.05, 0.4], [0.085, 0.6], [0.085, 0.7], [0, 0.7]], b.grain, b.wood, [e * 1.02, 0, k * 0.48]);
      }
    }
    box(0, 0.68, 0, 2.3, 0.1, 1.2, b.shade(b.wood, 0.85));
    use("fabric");
    box(0, 0.76, 0, 2.27, 0.02, 1.17, b.tint);
    for (const e of [-1, 1]) {
      for (const k of [-1, 1]) box(k * 0.565, 0.787, e * 0.557, 1, 0.034, 0.046, b.shade(b.tint, 0.85));
      box(e * 1.107, 0.787, 0, 0.046, 0.034, 1, b.shade(b.tint, 0.85));
    }
    b.s.noShadow(() => {
      for (const x of [-1.1, 0, 1.1]) for (const e of [-1, 1]) b.turned([[0, 0], [0.056, 0], [0.056, 0.05], [0, 0.05]], "rubber", 0x08090a, [x, 0.7715, e * (x ? 0.55 : 0.58)]);
    });
    const balls = [0xd8a520, 0x1f4fa0, 0xb3261e, 0x5b2a86, 0xdd6b20, 0x1d7a46, 0x7a1d1d, 0x16181a];
    let n = 0;
    const put = (x: number, z: number, c: number) => b.add(new T.SphereGeometry(0.0285, b.fine ? 18 : 8, 12), "paint", c, [x, 0.799, z]);
    for (let i = 0; i < 5; i++) for (let j = 0; j <= i; j++) put(0.52 + i * 0.05, (j - i / 2) * 0.058, balls[n++ % 8]);
    put(-0.6, 0.12, 0xf4f1e6);
    b.rod(0.014, 1.4, "timber", 0xc79a63, [-1.05, 0.84, 0.36], [0, 0.2, -Math.PI / 2], 0.006);
  },
  exercise_bike(b) {
    const { pipe } = b.s,
      metal = 0x3a3d42;
    for (const z of [-0.42, 0.46]) b.soft([0.5, 0.05, 0.07], "rubber", 0x15171a, [0, 0.03, z], undefined, 0.022);
    pipe([0, 0.05, -0.42], [0, 0.3, 0.05], 0.03, metal);
    pipe([0, 0.05, 0.46], [0, 0.3, 0.05], 0.03, metal);
    pipe([0, 0.25, 0], [0, 0.82, -0.26], 0.026, metal);
    pipe([0, 0.25, 0.12], [0, 1.02, 0.38], 0.028, metal);
    b.turned([[0, -0.03], [0.2, -0.03], [0.24, -0.014], [0.24, 0.014], [0.2, 0.03], [0, 0.03]], "steel", b.home.kit.primary, [0, 0.33, 0.2], [0, 0, Math.PI / 2]);
    b.soft([0.2, 0.06, 0.27], "paint", 0x15171a, [0, 0.86, -0.27], [-0.06, 0, 0], 0.028);
    b.bent([[-0.24, 1.1, 0.24], [-0.2, 1.12, 0.36], [0, 1.03, 0.39], [0.2, 1.12, 0.36], [0.24, 1.1, 0.24]], 0.015, "rubber", 0x15171a);
    for (const e of [-1, 1]) {
      pipe([e * 0.05, 0.33, 0.04], [e * 0.09, 0.33 + e * 0.13, 0.08], 0.012, 0xa9aeb1);
      b.soft([0.1, 0.02, 0.09], "rubber", 0x15171a, [e * 0.14, 0.33 + e * 0.13, 0.08], undefined, 0.008);
    }
    b.soft([0.26, 0.17, 0.02], "paint", 0x101215, [0, 1.17, 0.42], [-0.5, Math.PI, 0], 0.008);
  },
  match_ball(b) {
    b.turned([[0, 0], [0.17, 0], [0.17, 0.03], [0.05, 0.06], [0.035, 0.14], [0.035, 0.78], [0.12, 0.86], [0.12, 0.885], [0, 0.885]], b.grain, b.wood, [0, 0, 0]);
    ball(b, [0, 0.99, 0], 0.11, b.home.kit.primary);
  },
  framed_shirt(b) {
    const [w, h] = [0.82, 1],
      { primary, secondary } = b.home.kit,
      cut = kitCut(primary, secondary, b.home.kit.pattern, b.home.kit.details);
    frame(b, w, h, 0.035, 0.06);
    b.s.use("fabric");
    b.s.box(0, h / 2, 0.008, w - 0.06, h - 0.06, 0.012, 0xdfd9cb);
    const { cloth, trim, inside } = shirt(0.31, b.fine),
      one = new T.Color(primary),
      mixed = new T.Color(),
      two = new T.Color(cut.patternColour);
    const hang = (geometry: T.BufferGeometry, colour: T.ColorRepresentation, sleeve = false, dyed = false) => {
      const own = creased(coat(geometry, "fabric", colour, 0)),
        { position, color } = own.attributes;
      if (dyed)
        for (let i = 0; i < position.count; i++) {
          const share = printed(cut.pattern, position.getX(i), position.getY(i), sleeve);
          if (!share) continue;
          // The folds were darkened already.
          const fold = color.getX(i) / Math.max(1e-3, one.r) || 1;
          mixed.copy(one).lerp(two, share);
          color.setXYZ(i, mixed.r * fold, mixed.g * fold, mixed.b * fold);
        }
      // Flat behind the glass
      const mesh = new T.Mesh(own.scale(0.95, 1.02, 0.32), b.s.palette.solid);
      mesh.position.set(0, h - 0.14, 0.034);
      mesh.receiveShadow = true;
      b.s.root.add(mesh);
    };
    const [body, , ...sleeves] = cloth,
      [collar, ...cuffs] = trim;
    hang(body, primary, false, true);
    sleeves.forEach((g) => hang(g, cut.sleeves ?? primary, true, !cut.sleeves));
    hang(collar, cut.collarColour);
    cuffs.forEach((g) => hang(g, cut.cuffs ?? cut.sleeves ?? primary));
    hang(inside, b.shade(primary, 0.25));
    b.picture(256, 48, (g) => {
      g.fillStyle = "#c9a55a";
      g.fillRect(0, 0, 256, 48);
      g.fillStyle = "#241c0c";
      g.textAlign = "center";
      g.font = "bold 24px sans-serif";
      g.fillText(b.home.club, 128, 33, 240);
    }, [0.26, 0.049], [0, 0.075, 0.016]);
  },
  painting: (b) => art(b, 1.1, 0.8),
  tall_painting: (b) => art(b, 0.7, 1),
  pitch_print(b) {
    const [w, h] = [0.75, 1.02];
    frame(b, w, h, 0.022, 0.035);
    const { tint, luck } = b;
    b.picture(480, 653, (g) => {
      g.fillStyle = tint;
      g.fillRect(0, 0, 480, 653);
      const bright = new T.Color(tint).getHSL({ h: 0, s: 0, l: 0 }).l > 0.5,
        ink = bright ? "#22303a" : "#efe9da";
      g.save();
      g.translate(420, 70);
      g.rotate(Math.PI / 2);
      pitch(g, 0, 0, 450, 360, ink);
      g.restore();
      // Twelve passes from the back to the goal
      let at = [240, 500];
      g.lineWidth = 3;
      for (let i = 0; i < 12; i++) {
        const next = i === 11 ? [240, 74] : [90 + luck() * 300, 470 - i * 33 + (luck() - 0.5) * 50];
        g.strokeStyle = g.fillStyle = i === 11 ? "#c8462f" : ink;
        g.setLineDash(i % 3 === 2 ? [7, 6] : []);
        g.beginPath();
        g.moveTo(at[0], at[1]);
        g.lineTo(next[0], next[1]);
        g.stroke();
        g.beginPath();
        g.arc(at[0], at[1], 6, 0, 7);
        g.fill();
        at = next;
      }
      g.fillStyle = ink;
      g.textAlign = "center";
      g.font = "bold 30px sans-serif";
      g.fillText("TWELVE PASSES", 240, 585);
      g.font = "19px sans-serif";
      g.fillText("one goal", 240, 615);
    }, [w - 0.04, h - 0.04], [0, h / 2, 0.012]);
  },
  scarf(b) {
    const { primary, secondary } = b.home.kit,
      { box, use } = b.s;
    use("fabric");
    const n = 9,
      wide = 1.22 / n;
    for (let i = 0; i < n; i++) b.soft([wide, 0.18, 0.018], "fabric", i % 2 ? secondary : primary, [(i - (n - 1) / 2) * wide, 0.11 + 0.008 * Math.sin(i * 1.7), 0.014], undefined, 0.006);
    b.s.near(() => {
      for (const e of [-1, 1]) for (let i = 0; i < 12; i++) box(e * 0.64, 0.032 + i * 0.0142, 0.014, 0.06, 0.006, 0.006, i % 2 ? secondary : primary, 0, (b.luck() - 0.5) * 0.3);
    });
    for (const e of [-1, 1]) b.rod(0.012, 0.03, "steel", 0xb08d4a, [e * 0.55, 0.19, 0], [Math.PI / 2, 0, 0]);
  },
  shelf(b) {
    b.soft([1.1, 0.035, 0.22], b.grain, b.wood, [0, 0.0175, 0.11], undefined, 0.008);
    for (const e of [-1, 1]) b.s.pipe([e * 0.42, 0.03, 0.19], [e * 0.42, 0.25, 0.004], 0.004, 0xb08d4a);
    books(b, -0.36, 0, 0.035, 0.11, 0.26, 0.17);
    const last = b.home.cups[b.home.cups.length - 1];
    if (last) cup(b, last.name, [0.2, 0.035, 0.11], 0.26);
    else b.turned([[0, 0], [0.04, 0], [0.07, 0.07], [0.04, 0.17], [0.024, 0.2], [0, 0.18]], "paint", 0xc7795a, [0.17, 0.035, 0.11]);
    b.turned([[0, 0], [0.045, 0], [0.055, 0.08], [0.048, 0.08], [0.044, 0.065], [0, 0.065]], "paint", paper, [0.34, 0.035, 0.11]);
    for (let i = 0; i < 9; i++) leafAt(b, [0.34, 0.1, 0.11], i * 2.4, 0.9 - (i % 3) * 0.35, 0.02, 0.055, leaf[i % 4]);
  },
  clock(b) {
    const { minute } = b.home,
      z = 0.04;
    b.turned([[0, 0], [0.175, 0], [0.18, 0.03], [0.17, 0.045], [0.162, 0.03], [0, 0.03]], b.grain, b.wood, [0, 0.18, 0], [Math.PI / 2, 0, 0]);
    b.turned([[0, 0.031], [0.162, 0.031]].reverse() as [number, number][], "paint", 0xf4f1ea, [0, 0.18, 0], [Math.PI / 2, 0, 0]);
    const { box, use } = b.s;
    use("paint");
    b.s.noShadow(() => {
      for (let i = 0; i < 12; i++) {
        const a = (i / 12) * Math.PI * 2;
        box(Math.sin(a) * 0.14, 0.18 + Math.cos(a) * 0.14, 0.033, i % 3 ? 0.005 : 0.009, 0.02, 0.003, dark, 0, -a);
      }
      for (const [a, long, wide] of [[(minute / 720) * Math.PI * 2, 0.08, 0.01], [((minute % 60) / 60) * Math.PI * 2, 0.12, 0.007]])
        box((Math.sin(a) * long) / 2.4, 0.18 + (Math.cos(a) * long) / 2.4, z - 0.003, wide, long, 0.003, dark, 0, -a);
    });
  },
  rug(b) {
    const { box, use } = b.s,
      [w, d] = [2.9, 2],
      line = b.shade(b.tint, new T.Color(b.tint).getHSL({ h: 0, s: 0, l: 0 }).l > 0.55 ? 0.45 : 2.2);
    b.s.noShadow(() => {
      use("fabric");
      box(0, 0.006, 0, w - 0.08, 0.012, d, b.tint);
      for (const inset of [0.12, 0.2]) {
        const t = inset < 0.15 ? 0.035 : 0.012;
        for (const e of [-1, 1]) {
          box(0, 0.0125, e * (d / 2 - inset), w - 0.08 - 2 * inset, 0.002, t, line);
          box(e * (w / 2 - 0.04 - inset), 0.0125, 0, t, 0.002, d - 2 * inset, line);
        }
      }
      for (let i = -3; i <= 3; i++)
        for (let j = -2; j <= 2; j++) {
          if ((i + j) % 2) continue;
          box(i * 0.35, 0.0125, j * 0.33, 0.2, 0.002, 0.2, line, Math.PI / 4);
          box(i * 0.35, 0.0132, j * 0.33, 0.14, 0.002, 0.14, b.tint, Math.PI / 4);
          box(i * 0.35, 0.0139, j * 0.33, 0.05, 0.002, 0.05, line, Math.PI / 4);
        }
    });
    b.s.near(() => {
      for (const e of [-1, 1]) for (let i = 0; i < 64; i++) box(e * (w / 2 - 0.02), 0.004, (i - 31.5) * (d / 64.5), 0.045, 0.004, 0.008, paper, (b.luck() - 0.5) * 0.5);
    });
  },
  round_rug(b) {
    b.s.noShadow(() => {
      const line = b.shade(b.tint, new T.Color(b.tint).getHSL({ h: 0, s: 0, l: 0 }).l > 0.55 ? 0.72 : 1.5);
      for (const [r, y, c] of [[1.1, 0, b.tint], [0.98, 0.002, line], [0.93, 0.004, b.tint], [0.62, 0.006, line], [0.57, 0.008, b.tint], [0.24, 0.01, line], [0.19, 0.012, b.tint]] as const) {
        const disc = new T.CylinderGeometry(r, r, 0.006, b.fine ? 64 : 24);
        b.add(unfold(disc), "fabric", c, [0, y + 0.003, 0]);
      }
    });
  },
  tall_plant(b) {
    pot(b, 0.2, 0.36);
    for (let i = 0; i < 17; i++) {
      const a = i * 2.4 + b.luck() * 0.4,
        high = 0.62 + (i / 17) * 0.75,
        out = 0.1 + 0.17 * Math.sin((i / 17) * Math.PI) + b.luck() * 0.05,
        tip: Point = [Math.sin(a) * out, high, Math.cos(a) * out];
      b.bent([[Math.sin(a) * 0.03, 0.31, Math.cos(a) * 0.03], [Math.sin(a) * out * 0.35, high * 0.72, Math.cos(a) * out * 0.35], tip], 0.006, "paint", leaf[2], 10);
      leafAt(b, tip, a, 0.75 - b.luck() * 0.35, 0.085 + b.luck() * 0.035, 0.15 + b.luck() * 0.05, leaf[i % 4]);
    }
  },
  small_plant(b) {
    pot(b, 0.13, 0.24);
    for (let i = 0; i < 16; i++) {
      const a = i * 2.4,
        k = i / 16;
      // Upright, narrow leaves
      const blade = new T.ConeGeometry(0.022, 0.32 + 0.18 * (1 - k), 5, 4).scale(1, 1, 0.3).translate(0, 0.2, 0);
      b.add(blade, "paint", b.shade(leaf[i % 4], 0.85 + b.luck() * 0.4), [Math.sin(a) * 0.07 * k, 0.17, Math.cos(a) * 0.07 * k], [0.1 + 0.32 * k, a, 0]);
    }
  },
};

/** An abstract picture around one colour. Each piece gets its own. */
function art(b: Bench, w: number, h: number) {
  frame(b, w, h, 0.02, 0.04);
  const { luck, tint } = b,
    size = 512;
  b.picture(Math.round((size * w) / h), size, (g) => {
    const W = g.canvas.width,
      H = g.canvas.height;
    g.fillStyle = "#eae3d4";
    g.fillRect(0, 0, W, H);
    const own = new T.Color(tint),
      tones = [0, 1, 2, 3].map((i) => "#" + own.clone().offsetHSL((luck() - 0.5) * 0.12, 0, (i - 1.5) * 0.11).getHexString());
    const inks = [...tones, "#22282f", "#d9a441"];
    // Broad shapes first, then an arc and a few lines
    for (let i = 0; i < 6; i++) {
      g.fillStyle = inks[Math.floor(luck() * (i < 4 ? 4 : 6))];
      g.globalAlpha = 0.86;
      const [x, y, r] = [luck() * W, luck() * H, (0.16 + luck() * 0.24) * H];
      g.beginPath();
      if (i % 3 === 0) g.arc(x, y, r, 0, 7);
      else if (i % 3 === 1) g.arc(x, y, r, Math.PI * luck(), Math.PI * (1.2 + luck()));
      else g.rect(x - r, y - r * 0.4, r * 2, r * (0.5 + luck()));
      g.fill();
    }
    g.globalAlpha = 1;
    g.strokeStyle = "#22282f";
    g.lineWidth = 4;
    for (let i = 0; i < 3; i++) {
      g.beginPath();
      g.moveTo(luck() * W, luck() * H);
      g.bezierCurveTo(luck() * W, luck() * H, luck() * W, luck() * H, luck() * W, luck() * H);
      g.stroke();
    }
    // The grain of the canvas
    g.fillStyle = "rgba(60,50,40,.05)";
    for (let i = 0; i < 2600; i++) g.fillRect(luck() * W, luck() * H, 2, 2);
  }, [w - 0.035, h - 0.035], [0, h / 2, 0.014]);
}
