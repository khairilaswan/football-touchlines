import * as T from "three";
import { Structure, pale, trim, warm, type Point } from "./architecture";

// Small things that stand around a club. All take the ground height `y`.
const dark = 0x24292d,
  oak = 0x96704a;

export function bench(s: Structure, x: number, y: number, z: number, yaw: number) {
  const { use } = s,
    at = (u: number, h: number, v: number): Point => [
      x + u * Math.cos(yaw) + v * Math.sin(yaw),
      y + h,
      z - u * Math.sin(yaw) + v * Math.cos(yaw),
    ];
  use("timber");
  for (const v of [-0.17, 0, 0.17]) s.box(...at(0, 0.45, v), 1.8, 0.04, 0.14, oak, yaw);
  for (const h of [0.66, 0.84]) s.box(...at(0, h, -0.27 - (h - 0.66) * 0.35), 1.8, 0.13, 0.035, oak, yaw, 0, -0.2);
  use("steel");
  for (const u of [-0.72, 0.72]) {
    s.box(...at(u, 0.215, -0.02), 0.06, 0.43, 0.42, dark, yaw);
    s.near(() => {
      s.pipe(at(u, 0.42, -0.24), at(u, 0.95, -0.36), 0.022, dark);
      s.pipe(at(u, 0.66, -0.3), at(u, 0.66, 0.2), 0.02, dark);
      s.pipe(at(u, 0.44, 0.2), at(u, 0.66, 0.2), 0.02, dark);
    });
  }
}

export function bin(s: Structure, x: number, y: number, z: number) {
  s.use("paint");
  s.pipe([x, y + 0.06, z], [x, y + 0.86, z], 0.25, 0x2c3a34);
  s.use("steel");
  s.pipe([x, y, z], [x, y + 0.06, z], 0.21, dark);
  s.pipe([x, y + 0.86, z], [x, y + 0.93, z], 0.28, 0x8f979b);
  s.near(() => {
    s.use("rubber");
    s.pipe([x, y + 0.925, z], [x, y + 0.935, z], 0.13, 0x0c0d0e);
    s.use("steel");
    s.pipe([x, y + 0.68, z], [x, y + 0.7, z], 0.256, 0x8f979b);
  });
}

export function bollard(s: Structure, x: number, y: number, z: number) {
  s.use("steel");
  s.pipe([x, y, z], [x, y + 0.95, z], 0.057, dark);
  s.pipe([x, y + 0.95, z], [x, y + 0.99, z], 0.07, 0xa7aeb1);
  s.near(() => {
    s.use("paint");
    s.pipe([x, y + 0.76, z], [x, y + 0.84, z], 0.0585, 0xe8e4d2);
    s.use("steel");
    s.pipe([x, y, z], [x, y + 0.02, z], 0.12, 0x666d71);
  });
}

/** Steel hoops for bicycles, in a row along x. */
export function bikeStands(s: Structure, x: number, y: number, z: number, count: number) {
  s.use("steel");
  for (let i = 0; i < count; i++) {
    const u = x + (i - (count - 1) / 2) * 0.9;
    for (const e of [-0.36, 0.36]) {
      s.pipe([u, y, z + e], [u, y + 0.68, z + e], 0.024, 0xaab1b4);
      s.pipe([u, y + 0.68, z + e], [u, y + 0.78, z + e * 0.72], 0.024, 0xaab1b4);
    }
    s.pipe([u, y + 0.78, z - 0.26], [u, y + 0.78, z + 0.26], 0.024, 0xaab1b4);
  }
}

/** A lamp on a round, stepped post. The arm points to where `armX` and `armZ` say, or the head sits on top. */
export function lampPost(s: Structure, x: number, y: number, z: number, height: number, armX: number, armZ: number) {
  const reach = 1.7;
  s.use("steel");
  s.pipe([x, y, z], [x, y + 1.1, z], 0.085, 0x59646b);
  s.pipe([x, y + 1.1, z], [x, height, z], 0.055, 0x59646b);
  if (armX || armZ) s.pipe([x, height - 0.02, z], [x + armX * (reach - 0.3), height + 0.12, z + armZ * (reach - 0.3)], 0.035, 0x59646b);
  const [hx, hz] = [x + armX * reach, z + armZ * reach],
    [w, d] = armX ? [0.78, 0.3] : [0.3, 0.78];
  s.box(hx, height + 0.1, hz, w, 0.09, d, 0x4b555b);
  s.lamp(1, hx, height + 0.045, hz, w - 0.12, 0.03, d - 0.08, warm);
  s.near(() => {
    s.use("steel");
    s.pipe([x, y, z], [x, y + 0.03, z], 0.17, 0x59646b);
    s.box(x, y + 0.7, z + 0.083, 0.09, 0.42, 0.012, 0x6d797f);
    s.pipe([x, y + 1.08, z], [x, y + 1.14, z], 0.09, 0x4b555b);
    s.box(hx, height + 0.155, hz, w * 0.5, 0.03, d * 0.7, 0x5e696f);
  });
}

/** A hanging banner with folds, `width` to the side `e` of a post. */
export function banner(
  s: Structure,
  x: number,
  top: number,
  z: number,
  e: number,
  width: number,
  height: number,
  colours: [string, string],
) {
  s.use("steel");
  for (const y of [top + 0.04, top - height - 0.04]) s.pipe([x, y, z], [x + e * (width + 0.12), y, z], 0.018, 0xb9bfc2);
  const cloth = (from: number, to: number, colour: string) => {
    const n = 10,
      rows = 4,
      sheet = new T.PlaneGeometry(width, from - to, n, rows),
      { position, uv } = sheet.attributes;
    for (let i = 0; i < position.count; i++) {
      const u = position.getX(i) / width + 0.5,
        y = position.getY(i) + (from + to) / 2,
        // Folds hang from the upper bar and fade towards the hem.
        hang = 0.35 + 0.65 * Math.sin(Math.PI * Math.min(1, Math.max(0, (top - y) / height)));
      const fold = Math.sin(u * 15 + (top - y) * 0.7) * 0.03 + Math.sin(u * 6.1 + 1.3) * 0.035;
      position.setXYZ(i, x + e * (0.08 + u * width), y, z + fold * hang);
      uv.setXY(i, u * width, y);
    }
    if (e < 0) sheet.setIndex(Array.from(sheet.index!.array).reverse());
    sheet.computeVertexNormals();
    const back = sheet.clone();
    back.setIndex(Array.from(sheet.index!.array).reverse());
    back.computeVertexNormals();
    s.shape(sheet, "fabric", colour, 0);
    s.shape(back, "fabric", colour, 0);
  };
  cloth(top, top - height * 0.86, colours[0]);
  cloth(top - height * 0.86, top - height, colours[1]);
}

/** Posts with rails, and wire mesh for those who stand near. It runs along x or, turned, along z. */
export function fence(s: Structure, from: [number, number], to: [number, number], y: number, height: number, colour: number, every = 3) {
  const length = Math.hypot(to[0] - from[0], to[1] - from[1]),
    n = Math.max(1, Math.round(length / every)),
    at = (k: number, h: number): Point => [from[0] + (to[0] - from[0]) * k, y + h, from[1] + (to[1] - from[1]) * k];
  s.use("steel");
  for (let i = 0; i <= n; i++) s.pipe(at(i / n, 0), at(i / n, height), 0.035, colour);
  for (const h of [0.08, height - 0.04]) s.pipe(at(0, h), at(1, h), 0.02, colour);
  s.near(() => {
    const yaw = Math.atan2(-(to[1] - from[1]), to[0] - from[0]);
    for (let i = 1; i < length / 0.2; i++) s.box(...at((i * 0.2) / length, height / 2), 0.008, height - 0.12, 0.008, colour, yaw);
    for (let h = 0.3; h < height - 0.1; h += 0.3) s.box(...at(0.5, h), length, 0.008, 0.012, colour, yaw);
  });
}

/** A shelter with a row of seats. Players look towards -z. */
export function dugout(s: Structure, x: number, y: number, z: number, length: number, colour: T.ColorRepresentation, roofed: boolean) {
  const { box: b, use } = s;
  use("concrete");
  b(x, y + 0.03, z, length + 0.4, 0.12, 2.1, 0x9a9d9b);
  const seats = Math.floor(length / 0.62);
  for (let i = 0; i < seats; i++) {
    const u = x + (i - (seats - 1) / 2) * 0.62;
    use("paint");
    b(u, y + 0.5, z + 0.35, 0.5, 0.08, 0.46, colour);
    b(u, y + 0.83, z + 0.62, 0.5, 0.62, 0.07, colour, 0, 0, 0.16);
    s.near(() => {
      use("steel");
      for (const k of [-0.18, 0.18]) s.pipe([u + k, y + 0.08, z + 0.4], [u + k, y + 0.47, z + 0.4], 0.018, dark);
    });
  }
  use("steel");
  s.pipe([x - length / 2, y + 0.4, z + 0.44], [x + length / 2, y + 0.4, z + 0.44], 0.03, dark);
  if (!roofed) return;
  const wall = z + 0.92,
    top = y + 2.15;
  use("paint");
  b(x, y + 0.42, wall, length + 0.1, 0.7, 0.05, colour);
  use("glass");
  b(x, y + 1.35, wall, length + 0.06, 1.15, 0.025, 0x9db4bb);
  use("steel");
  for (let i = 0; i <= 4; i++) {
    const u = x + (i / 4 - 0.5) * length;
    s.pipe([u, y + 0.08, wall], [u, y + 1.9, wall], 0.035, 0xc3c9cc);
    s.pipe([u, y + 1.9, wall], [u, top + 0.02, wall - 0.35], 0.035, 0xc3c9cc);
    s.pipe([u, top + 0.02, wall - 0.35], [u, top + 0.12, z - 0.95], 0.035, 0xc3c9cc);
  }
  use("cladding");
  b(x, top + 0.1, z - 0.18, length + 0.2, 0.045, 1.62, pale, 0, 0, -0.065);
  b(x, top - 0.07, wall - 0.17, length + 0.2, 0.045, 0.46, pale, 0, 0, 0.62);
  use("paint");
  b(x, top + 0.14, z - 0.98, length + 0.24, 0.16, 0.05, colour);
  for (const e of [-1, 1]) {
    use("glass");
    b(x + e * (length / 2 + 0.04), y + 1.1, z + 0.3, 0.025, 1.8, 1.2, 0x9db4bb);
    use("steel");
    s.pipe([x + e * (length / 2 + 0.04), y + 0.08, z - 0.32], [x + e * (length / 2 + 0.04), top + 0.02, z - 0.32], 0.03, 0xc3c9cc);
  }
}

/** Ticket gates in a row along x, with rails for the queue on the side of +z. */
export function turnstiles(s: Structure, x: number, y: number, z: number, count: number) {
  const { box: b, use, pipe } = s,
    pitch = 1.15;
  for (let i = 0; i <= count; i++) {
    const u = x + (i - count / 2) * pitch;
    use("steel");
    b(u, y + 0.5, z, 0.26, 1, 1.15, 0x9ba2a6);
    b(u, y + 1.03, z, 0.3, 0.06, 1.2, dark);
    for (const o of [0.75, 2.1, 3.5]) pipe([u, y, z + o], [u, y + 1.02, z + o], 0.022, 0xaab1b4);
    for (const h of [0.55, 1.02]) pipe([u, y + h, z + 0.6], [u, y + h, z + 3.5], 0.022, 0xaab1b4);
    if (i === count) continue;
    // Three arms turn on a hub at the cabinet.
    pipe([u + 0.13, y + 0.82, z], [u + 0.21, y + 0.82, z], 0.07, dark);
    for (const [h, o] of [
      [0.82, 0],
      [0.42, 0.34],
      [0.42, -0.34],
    ])
      pipe([u + 0.18, y + 0.82, z], [u + (o ? 0.42 : 0.74), y + h, z + o], 0.019, 0xc6cbcd);
    s.near(() => {
      use("paint");
      b(u, y + 1.075, z + 0.38, 0.17, 0.03, 0.22, 0x11181d);
      b(u, y + 1.093, z + 0.38, 0.12, 0.006, 0.15, 0x3f8f63);
    });
  }
}

/** Belisha beacon at a zebra crossing. */
export function beacon(s: Structure, x: number, y: number, z: number) {
  for (let i = 0; i < 6; i++) {
    s.use("paint");
    s.pipe([x, y + i * 0.42, z], [x, y + (i + 1) * 0.42, z], 0.05, i % 2 ? 0x1c1e20 : 0xeeeeea);
  }
  s.shape(new T.SphereGeometry(0.17, 12, 8).translate(x, y + 2.66, z), "paint", 0xf08a1c, -0.5);
}

/** A road sign with no text. */
export function roadSign(s: Structure, x: number, y: number, z: number, yaw: number, kind: "give-way" | "parking") {
  s.use("steel");
  s.pipe([x, y, z], [x, y + 2.7, z], 0.03, 0x8b9397);
  const face = (geometry: T.BufferGeometry, colour: number, out: number) =>
    s.shape(
      geometry
        .translate(0, 0, out)
        .rotateY(yaw)
        .translate(x, y + 2.35, z),
      "paint",
      colour,
      0,
    );
  if (kind === "parking") {
    face(new T.BoxGeometry(0.5, 0.5, 0.02), 0x1f4f9c, 0.045);
    face(new T.BoxGeometry(0.07, 0.32, 0.01), 0xf2f2ee, 0.06);
    face(new T.TorusGeometry(0.075, 0.034, 4, 14).translate(0.04, 0.075, 0), 0xf2f2ee, 0.05);
    return;
  }
  for (const [r, colour, out] of [
    [0.32, 0xb51f23, 0.045],
    [0.2, 0xf4f4f0, 0.058],
  ])
    face(new T.CylinderGeometry(r, r, 0.012, 3).rotateY(Math.PI / 6).rotateX(Math.PI / 2), colour, out);
  s.use("steel");
  s.box(x, y + 2.35, z, 0.1, 0.4, 0.05, trim, yaw);
}
