import * as T from "three";
import { Structure, pale, steel, type Point } from "./architecture";
import type { Plot } from "./plan";
import { fence } from "./props";

const ground = 0.135;

/** A cone of soft plastic on its square foot. */
function cone(s: Structure, x: number, z: number, height: number, colour: number) {
  s.use("rubber");
  s.box(x, ground + 0.012, z, height * 0.62, 0.024, height * 0.62, colour);
  s.shape(
    new T.CylinderGeometry(height * 0.05, height * 0.22, height, 12, 1).translate(x, ground + height / 2 + 0.02, z),
    "rubber",
    colour,
    0,
  );
  s.near(() =>
    s.shape(
      new T.CylinderGeometry(height * 0.098, height * 0.133, height * 0.2, 12, 1, true).translate(x, ground + height * 0.66 + 0.02, z),
      "paint",
      pale,
      0,
    ),
  );
}

/** The flat plastic player that stands in a wall for free kicks. */
function mannequin(s: Structure, x: number, z: number, colour: number) {
  const outline = new T.Shape();
  outline.moveTo(-0.17, 0.42);
  outline.lineTo(-0.2, 0.9);
  outline.quadraticCurveTo(-0.3, 1.2, -0.28, 1.36);
  outline.quadraticCurveTo(-0.27, 1.47, -0.12, 1.51);
  outline.quadraticCurveTo(-0.06, 1.54, -0.07, 1.58);
  outline.absarc(0, 1.7, 0.125, Math.PI * 1.2, -Math.PI * 0.2, true);
  outline.quadraticCurveTo(0.06, 1.54, 0.12, 1.51);
  outline.quadraticCurveTo(0.27, 1.47, 0.28, 1.36);
  outline.quadraticCurveTo(0.3, 1.2, 0.2, 0.9);
  outline.lineTo(0.17, 0.42);
  for (const [w, y0, y1] of [
    [0.09, 1.02, 1.12],
    [0.12, 1.24, 1.32],
  ]) {
    const hole = new T.Path();
    hole.moveTo(-w, y0);
    hole.lineTo(w, y0);
    hole.lineTo(w, y1);
    hole.lineTo(-w, y1);
    hole.closePath();
    outline.holes.push(hole);
  }
  const body = new T.ExtrudeGeometry(outline, {
    depth: 0.045,
    bevelEnabled: true,
    bevelSize: 0.012,
    bevelThickness: 0.012,
    bevelSegments: 1,
    curveSegments: 5,
  });
  s.shape(body.translate(x, ground, z - 0.02), "paint", colour, 0);
  s.use("steel");
  for (const e of [-0.1, 0.1]) s.pipe([x + e, ground, z], [x + e, ground + 0.5, z], 0.014, 0x9aa1a5);
}

/** A goal of round bars with a net. The mouth looks towards `+z`. */
export function goal(s: Structure, x: number, z: number, width: number, height: number, depth: number, colour: number) {
  const bar = height > 2 ? 0.06 : 0.035,
    top = ground + height;
  s.use("paint");
  for (const e of [-1, 1]) {
    const u = x + (e * width) / 2;
    s.pipe([u, ground, z], [u, top + bar, z], bar, colour);
    s.pipe([u, top, z], [u, top - 0.05, z - depth * 0.42], bar * 0.6, colour);
    s.pipe([u, top - 0.05, z - depth * 0.42], [u, ground + 0.03, z - depth], bar * 0.6, colour);
    s.pipe([u, ground + 0.03, z], [u, ground + 0.03, z - depth], bar * 0.6, colour);
  }
  s.pipe([x - width / 2, top, z], [x + width / 2, top, z], bar, colour);
  s.pipe([x - width / 2, ground + 0.03, z - depth], [x + width / 2, ground + 0.03, z - depth], bar * 0.6, colour);
  const back = (k: number): Point =>
    k < 0.3
      ? [0, top - 0.02 - 0.05 * (k / 0.3), z - depth * 0.42 * (k / 0.3)]
      : [0, T.MathUtils.lerp(top - 0.07, ground, (k - 0.3) / 0.7), z - depth * T.MathUtils.lerp(0.42, 1, (k - 0.3) / 0.7)];
  const net = (cell: number, thick: number) => {
    for (let u = -width / 2; u <= width / 2 + 0.01; u += cell)
      for (const [a, c] of [
        [back(0), back(0.3)],
        [back(0.3), back(1)],
      ])
        s.pipe([x + u, a[1], a[2]], [x + u, c[1], c[2]], thick, 0xe8e9e4);
    for (let k = 0; k <= 1; k += cell / (height + depth)) {
      const [, y, at] = back(k);
      s.pipe([x - width / 2, y, at], [x + width / 2, y, at], thick, 0xe8e9e4);
    }
  };
  s.use("fabric");
  s.noShadow(() => net(height > 2 ? 0.5 : 0.3, 0.007));
  s.near(() => {
    net(0.125, 0.0025);
    for (const e of [-1, 1])
      for (let y = 0.12; y < height; y += 0.12) {
        const reach = depth * (y > height - 0.05 ? 0.42 : T.MathUtils.lerp(1, 0.42, y / height));
        s.pipe([x + (e * width) / 2, ground + y, z], [x + (e * width) / 2, ground + y, z - reach], 0.0025, 0xe8e9e4);
      }
  });
}

function ball(s: Structure, x: number, y: number, z: number, round = 2) {
  s.shape(new T.IcosahedronGeometry(0.11, round).translate(x, y + 0.11, z), "paint", 0xf0f0ec, 0);
}

export function drills(s: Structure, p: Plot) {
  const { box: b, use } = s,
    { level } = p.row,
    wear = s.wear;
  use("lawn");
  for (let i = 0; i < 10; i++) b(i * 4.1 - 18.45, 0.06, 0, 4.1, 0.15, 49, i % 2 ? 0x48602a : 0x546d32);
  for (const end of [-1, 1]) {
    s.mark(end * 19.5, ground + 0.01, 0, 0.12, 46, pale, wear);
    s.mark(0, ground + 0.01, end * 23, 39, 0.12, pale, wear);
    s.mark(end * 13, ground + 0.01, -11, 0.12, 16, pale, wear);
    fence(s, [end * 21, -24], [end * 21, 24], 0, 2.6, steel, 6);
  }
  for (const z of [-3, -19]) s.mark(0, ground + 0.01, z, 26, 0.12, pale, wear);
  if (level > 2)
    for (let i = 0; i < 3; i++) {
      const z = 5 + i * 6;
      use("paint");
      s.pipe([15.18, ground + 0.5, z], [16.82, ground + 0.5, z], 0.018, 0xffb12b);
      for (const x of [15.18, 16.82]) {
        s.pipe([x, ground, z], [x, ground + 0.5, z], 0.018, 0xffb12b);
        s.pipe([x, ground + 0.02, z - 0.22], [x, ground + 0.02, z + 0.22], 0.018, 0x2b2f33);
      }
    }
  for (let i = 0; i < level + 2; i++) {
    const x = i * 4 - 12;
    mannequin(s, x, -7, 0xf0c134);
    for (const z of [5, 10, 15]) cone(s, x, z, 0.46, 0xf0691c);
  }
  // Poles for a slalom, an agility ladder and a rack of balls.
  for (let i = 0; i < level + 3; i++) {
    use("paint");
    s.pipe([-16.5, ground, 1 + i * 1.6], [-16.5, ground + 1.6, 1 + i * 1.6], 0.014, i % 2 ? 0xe33b2e : 0xf2f2ec);
    use("rubber");
    s.pipe([-16.5, ground, 1 + i * 1.6], [-16.5, ground + 0.04, 1 + i * 1.6], 0.11, 0x25282b);
  }
  s.near(() => {
    use("fabric");
    for (const e of [-0.22, 0.22]) b(10.5 + e, ground + 0.012, 10, 0.025, 0.006, 9, 0xe9d23c);
    for (let i = 0; i <= 18; i++) b(10.5, ground + 0.016, 5.5 + i * 0.5, 0.44, 0.006, 0.04, 0xe9d23c);
  });
  use("steel");
  for (const h of [0.3, 0.75, 1.2])
    for (const e of [-0.13, 0.13]) s.pipe([-18.9, ground + h, -4 + e], [-16.9, ground + h, -4 + e], 0.014, 0x8a9296);
  for (const x of [-18.9, -16.9]) for (const e of [-0.2, 0.2]) s.pipe([x, ground, -4 + e], [x, ground + 1.35, -4 + e], 0.02, 0x8a9296);
  s.noShadow(() => {
    for (let i = 0; i < 4 + level * 4; i++) ball(s, -18.7 + (i % 8) * 0.235, ground + 0.24 + Math.floor(i / 8) * 0.45, -4, 1);
  });
  for (const [x, z] of [
    [2.2, -13],
    [-3.1, -10.4],
    [6.4, -14.6],
    [-6, 8.1],
    [1.7, 12.4],
    [8.3, 2.2],
  ])
    ball(s, x, ground - 0.02, z);
  goal(s, 0, -19, 7.32, 2.44, 2, pale);
  if (level > 1) for (const e of [-1, 1]) goal(s, e * 9, 20.5, 1.8, 1.2, 0.75, 0xe9e9e4);
  for (const e of [-1, 1]) {
    use("paint");
    s.pipe([e * 18, ground, 2], [e * 18, ground + 3.035, 2], 0.05, 0xe7b232);
  }
}
