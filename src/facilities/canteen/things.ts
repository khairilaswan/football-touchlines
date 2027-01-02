import * as T from "three";
import { Parts } from "../../talk/press3d/props";
import { FORK, GLASS, PLATE } from "../../talk/press3d/guest";
import { randomStream } from "../../screens/career/live/three/surfaces";

// What people eat, and what they eat it with. Every shape is made once and
// drawn many times. In the space of a chair: x to the left, z ahead, and y from
// the table up.

type Place = [x: number, y: number, z: number];
const china = 0xe9e8e2;

/** A pile of small things around `at`. */
function heap(random: () => number, [x, y, z]: Place, wide: number, n: number, one: (at: Place, k: number) => void) {
  for (let i = 0; i < n; i++) {
    const a = i * 2.4 + random(),
      r = wide * Math.sqrt((i + 0.4) / n);
    one([x + Math.sin(a) * r, y + (wide - r) * 0.42 + 0.003 * random(), z + Math.cos(a) * r], i);
  }
}
const ball = (r: number, flat = 1, n = 9) => new T.SphereGeometry(r, n, Math.ceil(n * 0.7)).scale(1, flat, 1);

function greens(p: Parts, random: () => number, at: Place, wide: number, n: number) {
  heap(random, at, wide, n, (spot, k) => p.add(ball(0.019, 0.35, 7), [0x4f7d2c, 0x6d9a38, 0x3d6a2a][k % 3], spot, [random() - 0.5, random() * 6, random() - 0.5], 0.5));
}
function broccoli(p: Parts, random: () => number, [x, y, z]: Place, n: number) {
  for (let i = 0; i < n; i++) {
    const [dx, dz] = [(i % 2) * 0.026 - 0.013, Math.floor(i / 2) * 0.027 - 0.02];
    for (let k = 0; k < 5; k++) p.add(new T.IcosahedronGeometry(0.0095, 1), k % 2 ? 0x3c6b2b : 0x4d7f34, [x + dx + Math.sin(k * 1.3) * 0.008, y + 0.014 + 0.004 * random(), z + dz + Math.cos(k * 1.3) * 0.008], undefined, 0.9);
  }
}

/** What the kitchen serves today. */
const dishes: ((p: Parts, random: () => number) => void)[] = [
  // Pasta with tomato sauce
  (p, random) => {
    heap(random, [0, 0, 0], 0.072, 26, (at, k) => p.add(new T.TorusGeometry(0.02 + 0.012 * random(), 0.0032, 5, 14, 4.4), k % 3 ? 0xe2c27c : 0xd8b265, at, [1.2 + random() * 0.7, random() * 6, 0], 0.5));
    heap(random, [0, 0.022, 0], 0.036, 12, (at) => p.add(ball(0.0125, 0.6, 7), 0xa5301c, at, undefined, 0.32));
    heap(random, [0, 0.042, 0], 0.014, 4, (at) => p.add(ball(0.007, 0.35, 6), 0x3f7430, at, [random(), random() * 6, 0], 0.5));
  },
  // Chicken, rice and greens
  (p, random) => {
    heap(random, [-0.038, 0, 0.024], 0.046, 46, (at) => p.add(ball(0.0062, 0.62, 5), 0xf1ecdc, at, [random(), random() * 6, 0], 0.7));
    for (let i = 0; i < 4; i++) p.add(ball(0.022, 0.55).scale(0.62, 1, 1.5), i % 2 ? 0xc98f4d : 0xb97a3a, [0.012 + i * 0.019, 0.011, -0.022 - i * 0.004], [0, 0.35, 0.3], 0.5);
    greens(p, random, [0.042, 0, 0.042], 0.03, 12);
  },
  // Salmon, potatoes and broccoli
  (p, random) => {
    p.box([0.05, 0.02, 0.105], 0xe58a63, [-0.034, 0.012, 0], [0, 0.3, 0], 0.42, 0.42);
    for (let i = 0; i < 5; i++) p.box([0.044, 0.0015, 0.003], 0xf2b08f, [-0.034 + i * 0.002, 0.0222, -0.034 + i * 0.017], [0, 0.55, 0], 0.5, 0);
    heap(random, [0.04, 0, -0.03], 0.034, 7, (at) => p.add(ball(0.015, 0.85, 8), 0xe3c76f, at, undefined, 0.55));
    broccoli(p, random, [0.038, 0, 0.042], 6);
  },
  // A large salad with egg
  (p, random) => {
    greens(p, random, [0, 0, 0], 0.08, 44);
    heap(random, [0.01, 0.022, 0], 0.055, 7, (at) => p.add(ball(0.0125, 0.9, 8), 0xc8372a, at, undefined, 0.25));
    for (let i = 0; i < 3; i++) {
      const at: Place = [-0.03 + i * 0.03, 0.036, 0.018 - i * 0.022];
      p.add(ball(0.019, 0.5), 0xf5f2ea, at, [0.2, i, 0], 0.4).add(ball(0.0098, 0.6, 8), 0xe7a827, [at[0], at[1] + 0.0055, at[2]], undefined, 0.5);
    }
  },
];
export const DISHES = dishes.length;

/** A tray with a plate, something beside it, and a napkin. The glass and the fork are on their own, because hands take them. */
export function meal(dish: number, tray: T.ColorRepresentation, left = true) {
  const p = new Parts(),
    random = randomStream(dish * 97 + 11),
    e = left ? 1 : -1;
  p.box([0.44, 0.008, 0.32], tray, [0, 0.005, 0.49], undefined, 0.62, 0.45);
  for (const s of [-1, 1]) {
    p.box([0.012, 0.016, 0.32], tray, [s * 0.215, 0.012, 0.49], undefined, 0.62, 0.3);
    p.box([0.44, 0.016, 0.012], tray, [0, 0.012, 0.49 + s * 0.155], undefined, 0.62, 0.3);
  }
  const at: Place = [0, 0.009, PLATE.z];
  p.turned([[0, 0.002], [0.062, 0], [0.072, 0.003], [0.122, 0.017], [0.124, 0.0195], [0.12, 0.0195], [0.076, 0.0075], [0, 0.0065]], china, at, undefined, 0.24, 36);
  const food = new Parts();
  dishes[dish](food, random);
  const plate = food.geometry();
  plate.translate(0, at[1] + 0.009, at[2]);
  // A small bowl: fruit or yoghurt
  const bowl: Place = [-e * 0.165, 0.009, 0.575];
  p.turned([[0, 0.002], [0.026, 0], [0.046, 0.032], [0.0435, 0.032], [0.026, 0.006], [0, 0.005]], china, bowl, undefined, 0.24, 24);
  if (dish % 2) p.add(ball(0.04, 0.16, 14), 0xf3eee4, [bowl[0], bowl[1] + 0.021, bowl[2]], undefined, 0.35).add(ball(0.008, 1, 7), 0x8d2340, [bowl[0] + 0.006, bowl[1] + 0.029, bowl[2]], undefined, 0.3);
  else heap(random, [bowl[0], bowl[1] + 0.012, bowl[2]], 0.029, 9, (spot, k) => p.add(ball(0.0115, 0.85, 7), [0xd9912f, 0x93b64a, 0xb8324a][k % 3], spot, undefined, 0.35));
  p.box([0.085, 0.002, 0.085], 0xf2f1ec, [-e * 0.165, 0.0105, 0.44], [0, 0.12, 0], 0.9, 0);
  const rest = p.geometry();
  return [rest, plate] as const;
}

/** A glass of water around its middle, open to +y. */
export function tumbler() {
  const p = new Parts();
  p.turned([[0, -0.048], [0.027, -0.05], [0.0335, 0.05], [0.032, 0.05], [0.0288, 0.024], [0, 0.024]], 0xa9bcc4, undefined, undefined, 0.06, 22);
  return p.geometry();
}
/** Where a glass stands, for somebody who drinks with that hand. */
export const glassAt = (side: number) => new T.Vector3(side * GLASS.x, GLASS.y, GLASS.z);

/** In the space of the hand that holds it: the fingers hang down and the thumb is ahead. `side` is -1 for the right hand. */
export function fork(side: number) {
  const p = new Parts(),
    steel = 0xb4b8ba;
  p.box([0.0085, 0.118, 0.0022], steel, [0, 0.062, 0], undefined, 0.22, 0);
  p.box([0.021, 0.024, 0.002], steel, [0, -0.006, 0], undefined, 0.22, 0.3);
  for (let i = 0; i < 4; i++) p.box([0.0026, 0.034, 0.0016], steel, [(i - 1.5) * 0.006, -0.033, 0], undefined, 0.22, 0);
  const g = p.geometry();
  // Its points are where the hand expects them, see `FORK`.
  g.translate(0, 0.05, 0);
  const mirror = new T.Vector3(side, 1, 1),
    y = FORK.way.clone().multiply(mirror).negate(),
    // Flat to the palm
    z = new T.Vector3(-side, 0, 0).addScaledVector(y, side * y.x).normalize();
  g.applyMatrix4(new T.Matrix4().makeBasis(new T.Vector3().crossVectors(y, z), y, z).setPosition(FORK.at.clone().multiply(mirror)));
  return g;
}
/** The glass in the hand around it. */
export const held = (side: number) => new T.Matrix4().makeRotationX(Math.PI / 2).setPosition(-side * 0.05, -0.083, 0.012);

/** A chair of one shell on four legs. */
export function chair(shell: T.ColorRepresentation, legs: T.ColorRepresentation, seat: number) {
  const p = new Parts();
  // Seat and back are one bent sheet.
  const profile: [number, number][] = [[0.225, -0.018], [0.2, 0], [0.05, -0.012], [-0.12, -0.012], [-0.19, 0.012], [-0.226, 0.07], [-0.245, 0.18], [-0.262, 0.31], [-0.278, 0.405]];
  const across = 9,
    points: number[] = [],
    index: number[] = [];
  for (const back of [0, 1])
    profile.forEach(([z, y], i) => {
      const t = i / (profile.length - 1),
        half = 0.215 + 0.008 * Math.sin(t * Math.PI) - 0.035 * T.MathUtils.smoothstep(t, 0.72, 1);
      for (let k = 0; k <= across; k++) {
        const u = (k / across) * 2 - 1,
          curl = 0.022 * u ** 4,
          up = T.MathUtils.smoothstep(t, 0.35, 0.65);
        points.push(u * half, seat + y + curl * (1 - up) - back * 0.009 * (1 - up), z + curl * 1.6 * up - back * 0.009 * up);
      }
    });
  const n = across + 1,
    rows = profile.length,
    sheet = n * rows;
  for (const back of [0, 1])
    for (let i = 0; i < rows - 1; i++)
      for (let k = 0; k < across; k++) {
        const a = back * sheet + i * n + k;
        if (back) index.push(a, a + 1, a + n, a + 1, a + n + 1, a + n);
        else index.push(a, a + n, a + 1, a + 1, a + n, a + n + 1);
      }
  const rim = (a: number, b: number) => index.push(a, a + sheet, b, b, a + sheet, b + sheet);
  for (let k = 0; k < across; k++) {
    rim(k, k + 1);
    rim((rows - 1) * n + k + 1, (rows - 1) * n + k);
  }
  for (let i = 0; i < rows - 1; i++) {
    rim((i + 1) * n, i * n);
    rim(i * n + across, (i + 1) * n + across);
  }
  const g = new T.BufferGeometry();
  g.setAttribute("position", new T.Float32BufferAttribute(points, 3));
  g.setIndex(index);
  g.computeVertexNormals();
  p.add(g, shell, undefined, undefined, 0.42);
  for (const e of [-1, 1]) {
    for (const [top, foot] of [[0.15, 0.205], [-0.13, -0.235]]) {
      const line = new T.LineCurve3(new T.Vector3(e * 0.15, seat - 0.018, top), new T.Vector3(e * 0.215, 0.002, foot));
      p.add(new T.TubeGeometry(line, 1, 0.0115, 8), legs, undefined, undefined, 0.35);
    }
    p.add(new T.TubeGeometry(new T.LineCurve3(new T.Vector3(e * 0.15, seat - 0.022, 0.15), new T.Vector3(e * 0.15, seat - 0.022, -0.13)), 1, 0.01, 6), legs, undefined, undefined, 0.35);
  }
  return p.geometry();
}

/** A cook's hat, around the joint of the head. */
export function hat() {
  const p = new Parts();
  p.turned([[0.099, 0], [0.101, 0.035], [0.1, 0.06], [0.118, 0.085], [0.122, 0.11], [0.105, 0.135], [0, 0.142]], 0xf4f4f0, undefined, undefined, 0.9, 30);
  const g = p.geometry();
  g.scale(0.92, 1, 1.08);
  g.rotateX(-0.16).translate(0, 0.118, -0.002);
  return g;
}
/** A spoon to serve with, in the hand. */
export function ladle(side: number) {
  const p = new Parts();
  p.rod(0.005, 0.005, 0.24, 0xb4b8ba, [0, -0.05, 0], undefined, 0.25, 8);
  p.add(new T.SphereGeometry(0.03, 14, 8, 0, Math.PI * 2, Math.PI / 2, Math.PI / 2), 0xb4b8ba, [0, -0.17, 0.02], [0.4, 0, 0], 0.25);
  const g = p.geometry();
  g.translate(-side * 0.035, -0.075, 0.025);
  return g;
}
