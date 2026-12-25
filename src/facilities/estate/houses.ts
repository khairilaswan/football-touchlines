import * as T from "three";
import { randomStream } from "../../screens/career/live/three/surfaces";
import { Structure, glass, warm } from "./architecture";
import type { Surface } from "./layers";
import { forecourt } from "./streets";

// Pairs of semi-detached houses. The rows nearest to the estate have real window
// reveals, the others only what shows from the air.

const bricks = [0x9b5f48, 0xa87058, 0x8a5644, 0xb08064],
  plaster = [0xe2dccb, 0xd8cdb4, 0xecebe4, 0xcfc4ae],
  doors = [0x22402f, 0x7a1f22, 0x1e3350, 0x2a2d30, 0x6d8c96, 0xd9d6cb],
  white = 0xecebe5,
  cream = 0xe6cf9f;
const eaves = 5.2,
  slope = 0.62,
  half = 5,
  over = 0.38;

interface House {
  x: number;
  z: number;
  /** 1 or -1: the front looks along this side of z. */
  front: number;
  brick: boolean;
  slate: boolean;
  near: boolean;
  /** Metres from the front wall to the pavement. */
  garden: number;
  seed: number;
}

/** Builds one pair and returns where a car stands on a drive. */
export function house(s: Structure, h: House) {
  const { box, use } = s,
    { x, z, front, near } = h,
    luck = randomStream(h.seed >>> 0);
  luck();
  const pick = <V>(list: readonly V[]) => list[Math.floor(luck() * list.length)];
  const masonry: Surface = h.brick ? "brick" : "render",
    wall = h.brick ? pick(bricks) : pick(plaster),
    roof = h.slate ? 0x565d66 : pick([0x6b5348, 0x7d4d3c, 0x665953]),
    rise = Math.tan(slope),
    ridge = eaves + rise * half;
  /** `out` is measured from the middle of the house to the front. */
  const b = (u: number, y: number, out: number, w: number, height: number, d: number, colour: T.ColorRepresentation, pitch = 0) =>
    box(x + u, y, z + front * out, w, height, d, colour, 0, 0, pitch * front);
  /** A round bar, or a square one where nobody comes near. */
  const pipe = (u0: number, y0: number, o0: number, u1: number, y1: number, o1: number, r: number, colour: number) => {
    if (near) s.pipe([x + u0, y0, z + front * o0], [x + u1, y1, z + front * o1], r, colour);
    else
      b(
        (u0 + u1) / 2,
        (y0 + y1) / 2,
        (o0 + o1) / 2,
        Math.abs(u1 - u0) + 2 * r,
        Math.abs(y1 - y0) + 2 * r,
        Math.abs(o1 - o0) + 2 * r,
        colour,
      );
  };

  const skin = near ? 0.12 : 0;
  use(masonry);
  b(0, eaves / 2, -skin / 2, 13, eaves, 10 - skin, wall);
  for (const e of [-1, 1]) {
    // The roof hides them from the sun of the shadow maps.
    const gable = new T.Shape([new T.Vector2(-half, eaves - 0.02), new T.Vector2(half, eaves - 0.02), new T.Vector2(0, ridge - 0.02)]);
    s.noShadow(() => s.shape(new T.ShapeGeometry(gable).rotateY((e * Math.PI) / 2).translate(x + e * 6.5, 0, z), masonry, wall));
  }
  // Openings: middle, sill, head, width.
  const openings: [number, number, number, number][] = [];
  for (const e of [-1, 1]) openings.push([e * 3.9, 0.85, 2.15, 2.1], [e * 3.9, 3.35, 4.65, 1.8], [e * 1.25, 3.55, 4.65, 0.95]);
  const doorAt = 1.25;
  if (near)
    s.noShadow(() => {
      const face = half - skin / 2;
      for (const [low, high] of [
        [0, 0.12],
        [2.2, 3.35],
        [4.65, eaves],
      ])
        b(0, (low + high) / 2, face, 13, high - low, skin, wall);
      for (const e of [-1, 1]) {
        for (const [from, to, low, high] of [
          [4.95, 6.5, 0.12, 2.2],
          [1.8, 2.85, 0.12, 2.2],
          [2.85, 4.95, 0.12, 0.85],
          [2.85, 4.95, 2.15, 2.2],
          [4.8, 6.5, 3.35, 4.65],
          [1.725, 3, 3.35, 4.65],
          [0.775, 1.725, 3.35, 3.55],
        ])
          b((e * (from + to)) / 2, (low + high) / 2, face, to - from, high - low, skin, wall);
      }
      b(0, 1.16, face, 1.4, 2.08, skin, wall);
      b(0, 4, face, 1.55, 1.3, skin, wall);
    });
  /** Something flat on a wall that is only seen from far away. `way` is 1 on the front and -1 on the back. */
  const flat = (
    u: number,
    y: number,
    out: number,
    w: number,
    height: number,
    colour: T.ColorRepresentation,
    surface: Surface,
    way: number,
    wear?: number,
  ) =>
    s.shape(
      new T.PlaneGeometry(w, height).rotateY(front * way > 0 ? 0 : Math.PI).translate(x + u, y, z + front * way * (half + out)),
      surface,
      colour,
      wear,
    );
  /** A window: a white frame, panes set into it, and the sill. Behind some a blind is down, which glows when it gets dark. */
  function light(u: number, low: number, high: number, width: number, way: number) {
    const mid = (low + high) / 2,
      tall = high - low,
      deep = half - skin,
      blind = luck() < 0.28;
    if (!near || way < 0) {
      flat(u, mid, 0.04, width, tall, white, "paint", way);
      return blind
        ? flat(u, mid, 0.07, width - 0.14, tall - 0.12, cream, "paint", way, -0.15)
        : flat(u, mid, 0.07, width - 0.14, tall - 0.12, glass, "glass", way);
    }
    use("paint");
    b(u, mid, deep + 0.015, width, tall, 0.05, white);
    use("glass");
    for (const e of [-1, 1]) {
      const pane = u + (e * width) / 4 - e * 0.015;
      if (blind) s.lamp(0.15, x + pane, mid, z + front * (deep + 0.022), width / 2 - 0.09, tall - 0.12, 0.05, cream);
      else b(pane, mid, deep + 0.022, width / 2 - 0.09, tall - 0.12, 0.05, glass);
    }
    use("concrete");
    b(u, low - 0.04, half + 0.02, width + 0.16, 0.08, 0.2, 0xc9c5b9);
    s.near(() => {
      use("paint");
      b(u, high - tall * 0.3, deep + 0.045, width - 0.08, 0.04, 0.03, white);
      use(h.brick ? "brick" : "concrete");
      b(u, high + 0.11, half + 0.004, width + 0.24, 0.2, 0.012, h.brick ? new T.Color(wall).multiplyScalar(0.75) : 0xd8d4c8);
      if (blind) return;
      use("fabric");
      // Curtains, drawn to the sides.
      for (const k of [-1, 1]) b(u + k * width * 0.4, mid, deep + 0.049, width * 0.12, tall - 0.14, 0.004, 0x8f897c);
    });
  }
  s.noShadow(() => {
    for (const [u, low, high, width] of openings) for (const way of [1, -1]) light(u, low, high, width, way);
  });
  for (const e of [-1, 1]) {
    // Front door under a small porch, and the back door.
    const u = e * doorAt,
      deep = half - skin,
      colour = pick(doors);
    const porch = () => {
      use(h.slate ? "steel" : "rooftile");
      b(u, 2.42, half + 0.36, 1.5, 0.07, 0.86, roof, 0.32);
    };
    if (near) porch();
    s.noShadow(() => {
      flat(-u, 1.1, 0.03, 0.9, 2.05, white, "paint", -1);
      if (near) {
        use("paint");
        b(u, 1.14, deep + 0.03, 1.06, 2.12, 0.06, white);
        b(u, 1.12, deep + 0.055, 0.88, 2, 0.05, colour);
        for (const k of [-1, 1]) b(u + k * 0.64, 2.2, half + 0.26, 0.06, 0.07, 0.6, white, 0.5);
      } else {
        porch();
        flat(u, 1.14, 0.04, 1.06, 2.12, white, "paint", 1);
        flat(u, 1.12, 0.07, 0.88, 2, colour, "paint", 1);
      }
      use("concrete");
      b(u, 0.09, half + 0.24, 1.25, 0.18, 0.5, 0xaaa79c);
    });
    if (near) {
      s.near(() => {
        use("glass");
        b(u, 1.75, deep + 0.075, 0.5, 0.42, 0.02, 0x8b9a9c);
        use("paint");
        for (const k of [-1, 1]) b(u + k * 0.2, 0.65, deep + 0.084, 0.28, 0.72, 0.012, new T.Color(colour).multiplyScalar(1.15));
        use("steel");
        b(u, 1.12, deep + 0.086, 0.26, 0.05, 0.012, 0xc4a65a);
        b(u - e * 0.36, 1.15, deep + 0.1, 0.03, 0.14, 0.05, 0xc4a65a);
        b(u + 0.75, 1.6, half + 0.01, 0.16, 0.12, 0.02, 0xe9e6da);
      });
      s.lamp(0.3, x + u + 0.75, 1.95, z + front * (half + 0.06), 0.12, 0.2, 0.1, warm);
    }
  }
  // Roof: tiles, ridge, boards along the gables, gutters and their pipes.
  const length = (half + over) / Math.cos(slope),
    mid = ridge - (rise * (half + over)) / 2;
  use("rooftile");
  for (const k of [-1, 1]) b(0, mid + 0.1, (k * (half + over)) / 2, 13.5, 0.13, length, roof, slope * k);
  s.noShadow(() => {
    for (const k of [-1, 1]) {
      const edge = k * (half + over),
        y = ridge - rise * (half + over);
      use("paint");
      for (const e of [-1, 1]) b(e * 6.72, mid - 0.02, edge / 2, 0.04, 0.2, length, white, slope * k);
      if (near) b(0, y + 0.03, k * (half + over - 0.05), 13.4, 0.17, 0.03, white);
      use("steel");
      pipe(-6.72, y + 0.06, edge + k * 0.05, 6.72, y + 0.06, edge + k * 0.05, 0.06, 0x2a2c2e);
      if (k < 0) continue;
      for (const e of [-1, 1]) {
        pipe(e * 6.3, 0.05, half + 0.07, e * 6.3, y - 0.12, half + 0.07, 0.036, 0x2a2c2e);
        if (near) pipe(e * 6.3, y - 0.12, half + 0.07, e * 6.3, y + 0.03, half + over, 0.036, 0x2a2c2e);
      }
    }
    use("rooftile");
    pipe(-6.73, ridge + 0.17, 0, 6.73, ridge + 0.17, 0, 0.11, new T.Color(roof).multiplyScalar(0.85).getHex());
  });
  // The chimneys of both homes meet over the party wall, or stand at the ends.
  const together = luck() < 0.5;
  for (const e of together ? [0] : [-1, 1]) {
    use("brick");
    b(e * 6.1, ridge + 0.45, 0, together ? 1.5 : 0.8, 1.9, 0.62, h.brick ? wall : 0x9b6a54);
    s.noShadow(() => {
      b(e * 6.1, ridge + 1.32, 0, together ? 1.6 : 0.9, 0.16, 0.72, h.brick ? wall : 0x9b6a54);
      use("rooftile");
      const pots = together ? [-0.5, -0.17, 0.17, 0.5] : [-0.18, 0.18];
      for (const u of pots) pipe(e * 6.1 + u, ridge + 1.4, 0, e * 6.1 + u, ridge + 1.78, 0, 0.1, 0xa5603f);
      use("steel");
      b(e * 6.1, ridge - 0.02, 0, (together ? 1.5 : 0.8) + 0.12, 0.5, 0.74, 0x6e7478);
    });
  }
  s.near(() => {
    use("steel");
    const u = together ? 0.6 : 5.8;
    pipe(u, ridge + 1.2, 0, u, ridge + 2.7, 0, 0.018, 0x9aa0a3);
    pipe(u - 0.5, ridge + 2.6, 0, u + 0.5, ridge + 2.6, 0, 0.012, 0x9aa0a3);
    for (let i = 0; i < 6; i++) pipe(u - 0.45 + i * 0.18, ridge + 2.6, -0.2, u - 0.45 + i * 0.18, ridge + 2.6, 0.2, 0.007, 0x9aa0a3);
  });

  // Front gardens: a path to each door, a low wall or nothing, and sometimes a drive.
  const { garden } = h,
    street = half + garden,
    drives: number[] = [];
  for (const e of [-1, 1]) {
    const drive = luck() < 0.6;
    s.noShadow(() => {
      use("paving");
      b(e * doorAt, 0.03, half + garden / 2 + 0.2, 1.1, 0.12, garden - 0.4, 0xaaa89d);
      if (!drive) return;
      use(luck() < 0.5 ? "paving" : "asphalt");
      b(e * 5.35, 0.035, half + garden / 2, 2.6, 0.13, garden, 0x8b8880);
    });
    if (drive && luck() < (near ? 0.6 : 0.3)) drives.push(e);
    if (near || luck() < 0.6) {
      const to = drive ? 4.05 : 7.3,
        from = doorAt + 0.75;
      use("brick");
      b((e * (from + to)) / 2, 0.36, street - 0.14, to - from, 0.6, 0.22, h.brick ? wall : 0x9b6a54);
      s.noShadow(() => {
        for (const u of [from, to]) b(e * u, 0.44, street - 0.14, 0.34, 0.8, 0.34, h.brick ? wall : 0x9b6a54);
        use("concrete");
        b((e * (from + to)) / 2, 0.69, street - 0.14, to - from + 0.06, 0.07, 0.3, 0xb9b5a9);
      });
    }
    // Bins wait beside the house.
    if (near && luck() < 0.7) {
      use("paint");
      for (const [i, colour] of [0x2f3a33, 0x4b3a2c].entries()) {
        b(e * 6.95, 0.52, 3.6 - i * 0.7, 0.55, 0.95, 0.6, colour);
        b(e * 6.95, 1.02, 3.62 - i * 0.7, 0.6, 0.07, 0.68, colour);
      }
    }
  }
  // Back gardens: boarded fences, and a shed here and there.
  use("timber");
  b(7.5, 0.9, -9.5, 0.05, 1.7, 8.6, 0x8a6a4a);
  b(0, 0.9, -9.5, 0.05, 1.7, 8.6, 0x86684c);
  if (luck() < 0.45) {
    const u = luck() < 0.5 ? -5.6 : 5.4;
    b(u, 1.05, -12, 2.2, 2.1, 1.7, 0x7b5f45);
    use("rubber");
    b(u, 2.2, -12, 2.5, 0.08, 2, 0x3a3d40, 0.14);
  }
  return drives.map((e) => ({ x: x + e * 5.35, y: forecourt - 0.03, z: z + front * (half + garden / 2 + 0.1) }));
}
