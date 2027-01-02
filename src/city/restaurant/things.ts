import * as T from "three";
import { Parts } from "../../talk/press3d/props";
import { GLASS, PLATE } from "../../talk/press3d/guest";
import { randomStream } from "../../screens/career/live/three/surfaces";
import type { ChairKind, Look } from "./look";
import { luckOf, SEAT, tops, type Kind } from "./plan";

// Chairs, the feet of the tables, and what is on them. Every shape is made
// once and drawn many times. What belongs to a seat is in the space of its
// chair: x to the left, z ahead, and y from the table up.

type Place = [x: number, y: number, z: number];
const china = 0xe9e6dc,
  silver = 0xb4b8ba,
  crystal = 0xaebfc4;
const tube = (points: Place[], radius: number, steps = 20, sides = 8) => new T.TubeGeometry(new T.CatmullRomCurve3(points.map((p) => new T.Vector3(...p)), false, "centripetal"), steps, radius, sides);

/** A chair around the pelvis of whoever sits on it, and looks to +z. */
export function chair(kind: ChairKind, { frame, seat }: Pick<Look, "frame" | "seat">) {
  const p = new Parts(),
    y = SEAT;
  const legs = (top: number, foot: number, r0: number, r1: number, [front, back]: [number, number]) => {
    for (const e of [-1, 1]) for (const [z, out] of [[front, 0.03], [back, -0.035]]) p.add(tube([[e * top, y - 0.02, z], [e * ((top + foot) / 2), y / 2, z + out * 0.5], [e * foot, 0.003, z + out]], (r0 + r1) / 2, 3), frame, undefined, undefined, 0.42);
  };
  if (kind === "bentwood") {
    // A round seat in a hoop, and a back of two bent rods
    p.turned([[0, -0.006], [0.185, 0], [0.196, 0.012], [0.19, 0.02], [0, 0.012]], seat, [0, y - 0.02, 0.01], undefined, 0.55, 34);
    p.add(new T.TorusGeometry(0.2, 0.0145, 10, 40).rotateX(Math.PI / 2), frame, [0, y - 0.014, 0.01], undefined, 0.4);
    for (const e of [-1, 1]) p.add(tube([[e * 0.14, y - 0.02, 0.145], [e * 0.16, y * 0.5, 0.168], [e * 0.185, 0.003, 0.2]], 0.0135, 4), frame, undefined, undefined, 0.4);
    const hoop = (half: number, top: number, r: number, foot: boolean) =>
      p.add(
        tube(
          [
            ...(foot ? ([[-half - 0.03, 0.003, -0.225], [-half - 0.008, y * 0.55, -0.185]] as Place[]) : []),
            [-half, y - 0.01, -0.165],
            [-half - 0.004, y + 0.2, -0.212],
            [-half * 0.78, top - 0.05, -0.262],
            [0, top, -0.278],
            [half * 0.78, top - 0.05, -0.262],
            [half + 0.004, y + 0.2, -0.212],
            [half, y - 0.01, -0.165],
            ...(foot ? ([[half + 0.008, y * 0.55, -0.185], [half + 0.03, 0.003, -0.225]] as Place[]) : []),
          ],
          r,
          44,
        ),
        frame,
        undefined,
        undefined,
        0.4,
      );
    hoop(0.178, y + 0.45, 0.0145, true);
    hoop(0.098, y + 0.345, 0.0105, false);
    p.add(new T.TorusGeometry(0.155, 0.008, 6, 30).rotateX(Math.PI / 2), frame, [0, 0.2, 0.0], undefined, 0.42);
  } else if (kind === "spindle") {
    // A carved seat, a bow and seven sticks
    p.box([0.42, 0.036, 0.4], frame, [0, y - 0.012, 0.005], undefined, 0.45, 0.45);
    p.box([0.33, 0.014, 0.31], seat, [0, y + 0.008, 0.015], undefined, 0.7, 0.5);
    legs(0.15, 0.2, 0.016, 0.013, [0.145, -0.135]);
    for (const e of [-1, 1]) p.rod(0.0085, 0.0085, 0.27, frame, [e * 0.176, 0.19, 0.005], [Math.PI / 2, 0, 0], 0.45, 8);
    p.rod(0.0085, 0.0085, 0.35, frame, [0, 0.19, 0.005], [0, 0, Math.PI / 2], 0.45, 8);
    const bow: Place[] = [[-0.185, y, -0.16], [-0.192, y + 0.22, -0.215], [-0.14, y + 0.4, -0.262], [0, y + 0.45, -0.276], [0.14, y + 0.4, -0.262], [0.192, y + 0.22, -0.215], [0.185, y, -0.16]];
    p.add(tube(bow, 0.0125, 40), frame, undefined, undefined, 0.42);
    for (let i = -3; i <= 3; i++) {
      const u = i / 3.6,
        top = y + 0.445 - 0.12 * u ** 2 - 0.1 * u ** 4;
      p.add(tube([[i * 0.046, y, -0.17], [i * 0.05, (y + top) / 2, -0.222], [i * 0.049, top, -0.27]], 0.0062, 6, 6), frame, undefined, undefined, 0.45);
    }
  } else if (kind === "ladder") {
    // A seat of woven rush between four posts, with three slats
    const rush = new T.Color(seat);
    for (let i = 0; i < 4; i++) {
      const wide = 0.4 - 0.03 * (i / 3);
      for (let k = 0; k < 5; k++) p.box([wide - k * 0.075, 0.011, 0.015], rush.clone().multiplyScalar(0.84 + 0.05 * ((k + i) % 4)), [0, y - 0.004 + 0.0012 * k, (i < 2 ? 1 : -1) * (0.178 - k * 0.037 - (i % 2) * 0.018)], undefined, 0.85, 0.3);
      for (let k = 0; k < 5; k++) p.box([0.016, 0.011, 0.36 - k * 0.07], rush.clone().multiplyScalar(0.8 + 0.05 * ((k + i) % 4)), [(i < 2 ? 1 : -1) * (0.19 - k * 0.039 - (i % 2) * 0.019), y - 0.0045 + 0.0012 * k, 0], undefined, 0.85, 0.3);
    }
    p.box([0.37, 0.006, 0.34], rush.clone().multiplyScalar(0.72), [0, y - 0.007, 0], undefined, 0.9, 0);
    for (const e of [-1, 1]) {
      p.rod(0.017, 0.014, y + 0.02, frame, [e * 0.198, (y + 0.02) / 2, 0.185], undefined, 0.5, 12);
      p.add(tube([[e * 0.185, 0.003, -0.215], [e * 0.187, y, -0.19], [e * 0.187, y + 0.25, -0.222], [e * 0.187, y + 0.47, -0.285]], 0.0155, 16, 10), frame, undefined, undefined, 0.5);
      p.add(new T.SphereGeometry(0.02, 12, 8), frame, [e * 0.187, y + 0.48, -0.287], undefined, 0.5);
      for (const h of [0.13, 0.26]) p.rod(0.008, 0.008, 0.38, frame, [e * 0.19, h, -0.012], [Math.PI / 2, 0, 0], 0.5, 8);
    }
    for (const [h, z] of [[0.17, 0.187], [0.31, 0.187], [0.2, -0.205]]) p.rod(0.008, 0.008, 0.38, frame, [0, h, z], [0, 0, Math.PI / 2], 0.5, 8);
    for (const [h, tall] of [[0.14, 0.05], [0.27, 0.055], [0.405, 0.062]]) {
      const slat = new T.BoxGeometry(0.36, tall, 0.011, 10, 1, 1),
        { position } = slat.attributes;
      const z = -0.196 - 0.19 * h * h - 0.05 * h;
      for (let i = 0; i < position.count; i++) position.setZ(i, position.getZ(i) - 0.024 * (1 - (position.getX(i) / 0.18) ** 2));
      slat.computeVertexNormals();
      p.add(slat, frame, [0, y + h, z], [-0.1, 0, 0], 0.5);
    }
  } else {
    // A bent back with a cross in it
    p.box([0.4, 0.03, 0.39], seat, [0, y - 0.008, 0.005], undefined, 0.82, 0.48);
    p.box([0.415, 0.022, 0.405], frame, [0, y - 0.024, 0.005], undefined, 0.5, 0.4);
    legs(0.17, 0.195, 0.016, 0.014, [0.165, -0.165]);
    const back: Place[] = [[-0.185, y - 0.02, -0.175], [-0.192, y + 0.22, -0.215], [-0.165, y + 0.4, -0.262], [0, y + 0.435, -0.285], [0.165, y + 0.4, -0.262], [0.192, y + 0.22, -0.215], [0.185, y - 0.02, -0.175]];
    p.add(tube(back, 0.0145, 44), frame, undefined, undefined, 0.48);
    for (const e of [-1, 1]) p.add(tube([[e * 0.178, y + 0.07, -0.19], [0, y + 0.235, -0.248], [-e * 0.16, y + 0.395, -0.262]], 0.0085, 18), frame, undefined, undefined, 0.48);
    p.rod(0.009, 0.009, 0.37, frame, [0, y + 0.07, -0.19], [0, 0, Math.PI / 2], 0.48, 8);
    p.rod(0.0085, 0.0085, 0.36, frame, [0, 0.2, 0.0], [0, 0, Math.PI / 2], 0.48, 8);
  }
  return p.geometry();
}

/** What holds a table up, around the middle of the floor below it. */
export function trestle(p: Parts, kind: Kind, town: Look["town"], wood: number, [x, z]: [number, number], yaw: number, top: number) {
  const own = new Parts(),
    [a, b] = tops[kind].map((v) => v / 2),
    iron = 0x1d1f21;
  const post = (at: number) => {
    if (town === "british") {
      // Cast iron with four claws
      own.turned([[0.03, 0.05], [0.075, 0.06], [0.06, 0.1], [0.032, 0.14], [0.04, 0.24], [0.028, 0.34], [0.04, 0.5], [0.03, 0.62], [0.09, top - 0.03], [0, top - 0.03]], iron, [at, 0, 0], undefined, 0.45, 20);
      for (let k = 0; k < 4; k++) {
        const t = (k * Math.PI) / 2 + Math.PI / 4,
          [s, c] = [Math.sin(t), Math.cos(t)];
        own.add(tube([[at + s * 0.03, 0.12, c * 0.03], [at + s * 0.15, 0.085, c * 0.15], [at + s * 0.27, 0.018, c * 0.27]], 0.018, 8), iron, undefined, undefined, 0.45);
      }
    } else {
      own.box([0.09, top - 0.06, 0.09], wood, [at, (top - 0.04) / 2, 0], undefined, 0.6, 0.15);
      for (const e of [0, 1]) own.box(e ? [0.07, 0.06, 0.56] : [0.07, 0.05, 0.5], wood, [at, e ? 0.03 : top - 0.055, 0], undefined, 0.6, 0.2);
    }
  };
  if (kind === "long") {
    for (const e of [-1, 1]) {
      const at = e * (a - 0.3);
      if (town === "british") post(at);
      else {
        for (const s of [-1, 1]) own.add(tube([[at, top - 0.03, s * 0.12], [at, 0.01, s * (b - 0.08)]], 0.028, 1, 4), wood, undefined, undefined, 0.6);
        own.box([0.07, 0.05, 2 * b - 0.24], wood, [at, top - 0.055, 0], undefined, 0.6, 0.2);
      }
    }
    own.box([2 * a - 0.64, 0.05, 0.04], town === "british" ? iron : wood, [0, town === "british" ? 0.3 : 0.34, 0], undefined, 0.5, 0.2);
  } else if (kind === "four") for (const e of [-1, 1]) post(e * (a - 0.28));
  else post(0);
  p.merge(own, [x, 0, z], yaw);
}

const bottleShape: [number, number][] = [[0, 0.003], [0.035, 0], [0.038, 0.01], [0.038, 0.185], [0.033, 0.212], [0.016, 0.24], [0.0145, 0.3], [0.0165, 0.302], [0.0165, 0.312], [0, 0.312]];
/** A bottle of wine, oil or something stronger. */
export function bottle(p: Parts, at: Place, colour: number, label: number | null, size = 1, turn?: Place) {
  const own = new Parts();
  own.turned(bottleShape.map(([r, h]) => [r * size, h * size]), colour, undefined, undefined, 0.12, 14);
  if (label !== null) own.rod(0.0386 * size, 0.0386 * size, 0.075 * size, label, [0, 0.1 * size, 0], undefined, 0.75, 14);
  own.rod(0.0172 * size, 0.0172 * size, 0.05 * size, label ?? 0x2a2420, [0, 0.288 * size, 0], undefined, 0.5, 10);
  const one = own.geometry();
  p.take(one, at, turn);
}
export const BOTTLES = [0x1f3324, 0x2a2018, 0x3a1a1a, 0x46552c, 0x8a5a1e, 0x9eb3b4, 0x24303a];

/** An empty wine glass, standing. */
export function goblet(p: Parts, at: Place, size = 1) {
  p.turned([[0, 0.002], [0.032, 0], [0.03, 0.003], [0.005, 0.008], [0.004, 0.072], [0.018, 0.084], [0.035, 0.115], [0.036, 0.14], [0.03, 0.175], [0.0285, 0.175], [0.034, 0.14], [0.03, 0.112], [0, 0.088]].map(([r, h]) => [r * size, h * size] as [number, number]), crystal, at, undefined, 0.06, 18);
}

/** A place that waits for somebody: napkin, fork, knife and glasses. */
export function cover(linen: number) {
  const p = new Parts();
  p.box([0.1, 0.008, 0.2], linen, [0, 0.005, 0.44], undefined, 0.92, 0.3);
  p.box([0.1, 0.006, 0.1], linen, [0, 0.011, 0.49], undefined, 0.92, 0.3);
  for (const e of [-1, 1]) {
    p.box([0.011, 0.002, 0.19], silver, [e * 0.095, 0.0025, 0.43], undefined, 0.22, 0);
    p.box([e > 0 ? 0.021 : 0.017, 0.0022, 0.06], silver, [e * 0.095, 0.0027, 0.52], undefined, 0.22, 0.3);
  }
  goblet(p, [-0.15, 0, 0.58]);
  return p.geometry();
}

function heap(random: () => number, [x, y, z]: Place, wide: number, n: number, one: (at: Place, k: number) => void) {
  for (let i = 0; i < n; i++) {
    const a = i * 2.4 + random(),
      r = wide * Math.sqrt((i + 0.4) / n);
    one([x + Math.sin(a) * r, y + (wide - r) * 0.42 + 0.003 * random(), z + Math.cos(a) * r], i);
  }
}
const ball = (r: number, flat = 1, n = 9) => new T.SphereGeometry(r, n, Math.ceil(n * 0.7)).scale(1, flat, 1);
const leaves = (p: Parts, random: () => number, at: Place, wide: number, n: number) =>
  heap(random, at, wide, n, (spot, k) => p.add(ball(0.018, 0.35, 7), [0x4f7d2c, 0x6d9a38, 0x3d6a2a][k % 3], spot, [random() - 0.5, random() * 6, random() - 0.5], 0.5));

type Dish = (p: Parts, random: () => number) => void;
/** What the kitchen of each town cooks. */
const dishes: Record<Look["town"], Dish[]> = {
  british: [
    // Pie, mash and peas
    (p, random) => {
      p.rod(0.046, 0.05, 0.034, 0xb9763a, [-0.034, 0.018, -0.006], undefined, 0.6, 22);
      p.add(ball(0.05, 0.3, 16), 0xc98a47, [-0.034, 0.034, -0.006], undefined, 0.5);
      for (let k = 0; k < 12; k++) p.add(ball(0.0075, 0.8, 7), 0xa8672f, [-0.034 + Math.sin(k * 0.524) * 0.05, 0.034, -0.006 + Math.cos(k * 0.524) * 0.05], undefined, 0.55);
      heap(random, [0.046, 0, -0.03], 0.034, 11, (at) => p.add(ball(0.017, 0.75, 8), 0xeadca6, at, undefined, 0.7));
      heap(random, [0.036, 0, 0.046], 0.032, 46, (at) => p.add(ball(0.0045, 1, 6), 0x5d8a34, at, undefined, 0.4));
    },
    // Roast chicken, potatoes, carrots and gravy
    (p, random) => {
      for (const e of [0, 1]) p.add(ball(0.03, 0.62).scale(0.8, 1, 1.4), e ? 0xb87a36 : 0xa96a2c, [-0.03 + e * 0.028, 0.016, -0.02 - e * 0.02], [0, 0.5 - e, 0.2], 0.42);
      heap(random, [0.045, 0, 0.022], 0.036, 8, (at) => p.add(ball(0.016, 0.85, 8), 0xd6a648, at, undefined, 0.5));
      for (let i = 0; i < 6; i++) p.rod(0.0065, 0.004, 0.055, 0xd9752a, [-0.05 + i * 0.014, 0.008 + 0.004 * (i % 2), 0.046], [1.5, 0.3 * (i - 2), 0], 0.45, 8);
      p.add(ball(0.05, 0.05, 16), 0x6a3c1c, [-0.012, 0.002, 0.012], undefined, 0.2);
    },
    // Fish, chips and a lemon
    (p, random) => {
      p.add(ball(0.03, 0.5, 14).scale(0.9, 1, 2.3), 0xd09a45, [-0.036, 0.016, 0], [0, 0.35, 0], 0.55);
      for (let i = 0; i < 26; i++) p.box([0.01, 0.01, 0.045 + 0.02 * random()], i % 3 ? 0xe2b75b : 0xd5a445, [0.038 + (random() - 0.5) * 0.05, 0.008 + 0.022 * random(), (random() - 0.5) * 0.1], [0.3 * (random() - 0.5), random() * 3, 0], 0.55, 0.1);
      p.add(ball(0.016, 0.8, 9), 0xe8cf4a, [0.0, 0.012, 0.072], undefined, 0.4);
    },
  ],
  mediterranean: [
    // Rice with seafood
    (p, random) => {
      heap(random, [0, 0, 0], 0.076, 120, (at) => p.add(ball(0.0062, 0.62, 5), random() < 0.5 ? 0xe5b64a : 0xdca63a, at, [random(), random() * 6, 0], 0.6));
      for (let i = 0; i < 5; i++) p.add(new T.TorusGeometry(0.015, 0.0062, 7, 14, 4.2), 0xe07a4c, [Math.sin(i * 1.26) * 0.042, 0.036, Math.cos(i * 1.26) * 0.042], [1.35, i, 0], 0.35);
      for (let i = 0; i < 4; i++) p.add(ball(0.014, 0.5, 9).scale(0.7, 1, 1.4), 0x1f2024, [Math.sin(i * 1.57 + 0.6) * 0.062, 0.026, Math.cos(i * 1.57 + 0.6) * 0.062], [0.3, i * 1.57, 0], 0.25);
      heap(random, [0, 0.036, 0], 0.045, 9, (at) => p.add(ball(0.005, 0.7, 6), 0x4f7d2c, at, undefined, 0.5));
    },
    // Fish from the grill, lemon and leaves
    (p, random) => {
      p.add(ball(0.024, 0.55, 14).scale(1, 1, 3.1), 0x8d9296, [-0.03, 0.014, 0], [0, 0.3, 0], 0.3);
      p.add(new T.ConeGeometry(0.02, 0.03, 4).scale(1, 1, 0.25), 0x7c8186, [-0.055, 0.014, -0.082], [1.4, 0.3, 0], 0.35);
      for (let i = 0; i < 4; i++) p.box([0.04, 0.0015, 0.004], 0x3a342c, [-0.034 + i * 0.006, 0.0275, -0.03 + i * 0.02], [0, 0.8, 0], 0.6, 0);
      leaves(p, random, [0.046, 0, 0.02], 0.038, 16);
      p.add(ball(0.016, 0.8, 9), 0xe8cf4a, [0.03, 0.012, -0.055], undefined, 0.4);
      heap(random, [0.05, 0.02, 0.03], 0.02, 4, (at) => p.add(ball(0.009, 0.9, 8), 0xc8372a, at, undefined, 0.25));
    },
    // Pasta with tomatoes and basil
    (p, random) => {
      heap(random, [0, 0, 0], 0.07, 26, (at, k) => p.add(new T.TorusGeometry(0.02 + 0.012 * random(), 0.0032, 5, 14, 4.4), k % 3 ? 0xe2c27c : 0xd8b265, at, [1.2 + random() * 0.7, random() * 6, 0], 0.5));
      heap(random, [0, 0.022, 0], 0.038, 11, (at) => p.add(ball(0.0115, 0.7, 7), 0xb5351f, at, undefined, 0.3));
      heap(random, [0, 0.042, 0], 0.016, 5, (at) => p.add(ball(0.009, 0.3, 6), 0x3f7430, at, [random(), random() * 6, 0], 0.5));
    },
    // Lamb, peppers and potatoes
    (p, random) => {
      for (let i = 0; i < 3; i++) {
        p.add(ball(0.02, 0.6, 12).scale(1.2, 1, 1), 0x7c4426, [-0.04 + i * 0.03, 0.014, -0.02], [0, i, 0.2], 0.4);
        p.rod(0.0035, 0.0035, 0.05, 0xece2cc, [-0.04 + i * 0.03, 0.022, -0.055], [1.3, 0.2 * (i - 1), 0], 0.6, 8);
      }
      for (let i = 0; i < 8; i++) p.box([0.012, 0.005, 0.05], [0xc8372a, 0xd99a2b, 0x5d8a34][i % 3], [-0.03 + i * 0.01, 0.006 + 0.005 * (i % 2), 0.044], [0, i * 0.5, 0.1], 0.35, 0.3);
      heap(random, [0.052, 0, 0.012], 0.024, 5, (at) => p.add(ball(0.015, 0.85, 8), 0xd9ae55, at, undefined, 0.5));
    },
  ],
};
export const DISHES = (town: Look["town"]) => dishes[town].length;

/** The plate of somebody who eats, with the knife and the napkin beside it. */
export function dinner(town: Look["town"], dish: number, linen: number) {
  const p = new Parts(),
    random = randomStream(dish * 131 + (town === "british" ? 7 : 19));
  const at: Place = [0, 0, PLATE.z];
  p.turned([[0, 0.002], [0.075, 0], [0.086, 0.003], [0.136, 0.017], [0.138, 0.0195], [0.134, 0.0195], [0.088, 0.0075], [0, 0.0065]], china, at, undefined, 0.24, 40);
  if (town === "mediterranean") p.add(new T.TorusGeometry(0.128, 0.0016, 5, 44).rotateX(Math.PI / 2), 0x3a6f97, [0, 0.0188, PLATE.z], undefined, 0.3);
  const food = new Parts();
  dishes[town][dish](food, random);
  p.take(food.geometry(), [0, 0.0075, PLATE.z]);
  p.box([0.012, 0.002, 0.2], silver, [0.165, 0.0025, 0.45], undefined, 0.22, 0);
  p.box([0.09, 0.006, 0.15], linen, [-0.215, 0.004, 0.45], [0, 0.12, 0], 0.92, 0.3);
  return p.geometry();
}

/** A cup of coffee on its saucer. */
export function coffee() {
  const p = new Parts(),
    at: Place = [0, 0, PLATE.z];
  p.turned([[0, 0.002], [0.035, 0], [0.071, 0.009], [0.07, 0.011], [0.034, 0.004], [0, 0.004]], china, at, undefined, 0.24, 30);
  p.turned([[0, 0.005], [0.022, 0.005], [0.039, 0.036], [0.041, 0.056], [0.039, 0.056], [0.036, 0.046], [0, 0.046]], china, at, undefined, 0.24, 26);
  p.rod(0.0365, 0.0365, 0.001, 0x6b4327, [0, 0.0475, PLATE.z], undefined, 0.35, 24);
  p.rod(0.02, 0.02, 0.001, 0xc89d6c, [0.004, 0.0482, PLATE.z + 0.002], undefined, 0.6, 18);
  p.add(new T.TorusGeometry(0.014, 0.0032, 6, 14), china, [0.049, 0.033, PLATE.z], undefined, 0.24);
  p.box([0.008, 0.002, 0.09], silver, [-0.05, 0.011, PLATE.z], [0, 0.35, 0], 0.22, 0);
  return p.geometry();
}

/** A glass with a drink, around its middle, open to +y. The colour is that of the drink. */
export function drink(colour: number, stem: boolean) {
  const p = new Parts();
  if (stem) {
    p.turned([[0, -0.048], [0.032, -0.05], [0.03, -0.047], [0.0055, -0.042], [0.0045, 0.022], [0.02, 0.034], [0.036, 0.064]], crystal, undefined, undefined, 0.06, 22);
    p.turned([[0.0355, 0.063], [0.037, 0.088], [0.0365, 0.092], [0, 0.092]], colour, undefined, undefined, 0.08, 22);
    p.turned([[0.037, 0.09], [0.031, 0.125], [0.0298, 0.125], [0.0355, 0.09]], crystal, undefined, undefined, 0.06, 22);
  } else {
    p.turned([[0, -0.048], [0.027, -0.05], [0.0345, 0.038], [0.033, 0.038], [0, 0.038]], colour, undefined, undefined, 0.08, 22);
    p.turned([[0.0345, 0.036], [0.0362, 0.066], [0.0348, 0.066], [0.033, 0.036]], crystal, undefined, undefined, 0.06, 22);
  }
  return p.geometry();
}
/** Where a glass stands, for somebody who drinks with the left hand. */
export const glassAt = new T.Vector3(GLASS.x, GLASS.y - 0.015, GLASS.z);

/** In the middle of a table: a candle, salt and pepper, and something that belongs to the town. */
export function centre(p: Parts, { town, seed, accent }: Look, [x, y, z]: Place, yaw: number, k: number, long = 0) {
  const own = new Parts(),
    luck = luckOf(seed, 100 + k);
  const at = (a: number, b: number): Place => [a, 0, b];
  // The candle in its glass. Its flame is drawn with the lamps.
  own.turned([[0, 0.003], [0.033, 0], [0.036, 0.01], [0.036, 0.045], [0.034, 0.045], [0.033, 0.012], [0, 0.012]], town === "british" ? 0x8c6a3a : 0xa9bcc4, at(0, 0), undefined, 0.15, 20);
  own.rod(0.022, 0.022, 0.05, 0xf1ead6, [0, 0.033, 0], undefined, 0.6, 14);
  const side = long || 0.13;
  for (const e of [-1, 1]) {
    own.turned([[0, 0], [0.016, 0], [0.019, 0.03], [0.014, 0.052], [0, 0.058]], e > 0 ? 0xe9e6dc : town === "british" ? 0x3a2a20 : 0xa9623e, at(side + 0.02 * e, e * 0.022), undefined, 0.35, 14);
  }
  if (town === "mediterranean") {
    bottle(own, at(-side, 0.018), 0x8a8a2c, null, 0.68);
    if (luck() < 0.6) {
      // A small jug with a sprig of olive
      own.turned([[0, 0], [0.026, 0], [0.034, 0.03], [0.022, 0.065], [0.026, 0.08], [0.022, 0.08], [0, 0.06]], accent, at(-side - 0.085, -0.02), undefined, 0.35, 18);
      for (let i = 0; i < 12; i++) own.add(ball(0.013, 0.25, 6).scale(0.5, 1, 1.5), [0x66793f, 0x7f8f58][i % 2], [-side - 0.085 + Math.sin(i * 2.1) * 0.03, 0.1 + i * 0.008, -0.02 + Math.cos(i * 2.1) * 0.03], [0.6, i * 2.1, 0], 0.6);
    }
  } else if (luck() < 0.65) {
    // A bud vase
    own.turned([[0, 0], [0.018, 0], [0.024, 0.02], [0.009, 0.06], [0.011, 0.085], [0.009, 0.085], [0, 0.05]], crystal, at(-side, 0), undefined, 0.08, 16);
    own.rod(0.0016, 0.0016, 0.11, 0x53703a, [-side, 0.13, 0], [0.08, 0, 0.06], 0.6, 5);
    for (let i = 0; i < 9; i++) own.add(ball(0.0095, 0.55, 7), [0xd8c9b2, 0xc98a8a, 0xe2c65e][k % 3], [-side - 0.004 + Math.sin(i * 2.4) * 0.011, 0.183 + 0.003 * (i % 3), 0.007 + Math.cos(i * 2.4) * 0.011], [0.5, i * 2.4, 0], 0.6);
  } else own.box([0.1, 0.15, 0.003], 0xe8dfc8, [-side, 0.075, 0], [-0.16, 0.3, 0], 0.85, 0);
  p.merge(own, [x, y, z], yaw);
}

/** What the waiter carries: a plate on the hand. Around the middle of the plate. */
export function served(town: Look["town"]) {
  const p = new Parts();
  p.turned([[0, 0.002], [0.075, 0], [0.086, 0.003], [0.136, 0.017], [0.138, 0.0195], [0.134, 0.0195], [0.088, 0.0075], [0, 0.0065]], china, undefined, undefined, 0.24, 36);
  const food = new Parts();
  dishes[town][1](food, randomStream(5));
  p.take(food.geometry(), [0, 0.0075, 0]);
  return p.geometry();
}
