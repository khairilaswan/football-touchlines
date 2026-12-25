import * as T from "three";
import { Structure, glass, pale, steel, trim, warm, type Point } from "./architecture";
import type { Surface } from "./layers";
import type { Club, Plot } from "./plan";
import { coach } from "./vehicles";
import { drills } from "./training";

const dark = 0x2c353c,
  zinc = 0xa3aaad,
  white = 0xe9e8e2;
/** Depth of a window reveal: the core of a building lies this far behind its walls. */
const reveal = 0.24;

type Range = [from: number, to: number];
/** One wall, seen from outside: `u` to the right from its middle, `out` from its surface. */
function wallOf(s: Structure, yaw: number, away: number, cx = 0, cz = 0) {
  const sin = Math.round(Math.sin(yaw)),
    cos = Math.round(Math.cos(yaw));
  const at = (u: number, y: number, out: number): Point => [cx + u * cos + (away + out) * sin, y, cz - u * sin + (away + out) * cos];
  return {
    at,
    b: (
      u: number,
      y: number,
      out: number,
      width: number,
      height: number,
      depth: number,
      colour: T.ColorRepresentation,
      roll = 0,
      pitch = 0,
    ) => s.box(...at(u, y, out), width, height, depth, colour, yaw, roll, pitch),
    pipe: (from: Point, to: Point, radius: number, colour: T.ColorRepresentation) => s.pipe(at(...from), at(...to), radius, colour),
  };
}
type Wall = ReturnType<typeof wallOf>;

interface Glazing {
  bays: number;
  /** Lower and upper edge above the floor. */
  sill: number;
  head: number;
  gap: number;
  frame: number;
  /** Parts of the wall without a window, on the ground floor or on all floors. */
  solid: Range[];
  blind?: Range[];
}

/** A skin of masonry with real openings in front of the core of the building. */
function facade(s: Structure, wall: Wall, length: number, floors: number, h: number, masonry: Surface, colour: number, g: Glazing) {
  const { use } = s,
    { b } = wall,
    margin = 0.6,
    pitch = (length - 2 * margin) / g.bays,
    half = reveal / 2;
  for (let f = 0; f < floors; f++) {
    const y = f * h,
      low = y + g.sill,
      high = y + g.head;
    use(masonry);
    b(0, (y + low) / 2, -half, length, low - y, reveal, colour);
    b(0, (high + y + h) / 2, -half, length, y + h - high, reveal, colour);
    for (const e of [-1, 1])
      b((e * (length - margin - g.gap / 2)) / 2, (low + high) / 2, -half, margin + g.gap / 2, high - low, reveal, colour);
    for (let k = 0; k < g.bays; k++) {
      const u = (k + 0.5) * pitch + margin - length / 2,
        wide = pitch - g.gap,
        mid = (low + high) / 2,
        tall = high - low;
      use(g.gap < 0.3 ? "steel" : masonry);
      if (k)
        b(
          u - pitch / 2,
          mid,
          g.gap < 0.3 ? -reveal * 0.55 : -half,
          g.gap,
          tall,
          g.gap < 0.3 ? 0.14 : reveal,
          g.gap < 0.3 ? g.frame : colour,
        );
      if ([...(f ? [] : g.solid), ...(g.blind ?? [])].some(([from, to]) => u + wide / 2 > from && u - wide / 2 < to)) {
        use(masonry);
        b(u, mid, -half, pitch, tall, reveal, colour);
        continue;
      }
      const lights = Math.max(1, Math.round(wide / 1.25));
      s.noShadow(() => {
        use("glass");
        b(u, mid, -reveal + 0.03, wide, tall, 0.05, glass);
        use("steel");
        for (let i = 1; i < lights; i++) b(u + (i / lights - 0.5) * wide, mid, -reveal + 0.07, 0.055, tall, 0.07, g.frame);
      });
      use("concrete");
      b(u, low - 0.025, -0.03, wide + (g.gap < 0.3 ? g.gap : 0.16), 0.07, 0.36, trim);
      s.near(() => {
        use("paint");
        for (const e of [-1, 1]) {
          b(u + e * (wide / 2 - 0.035), mid, -reveal + 0.075, 0.07, tall, 0.085, g.frame);
          b(u, mid + e * (tall / 2 - 0.035), -reveal + 0.075, wide, 0.07, 0.085, g.frame);
        }
        for (let y = low + 1.6; y < high - 0.5; y += 1.6) b(u, y, -reveal + 0.07, wide, 0.05, 0.07, g.frame);
        // One light opens: a second frame and its handle.
        const own = wide / lights,
          sash = u - wide / 2 + own / 2;
        if (tall < 3) {
          for (const e of [-1, 1]) {
            b(sash + e * (own / 2 - 0.07), mid, -reveal + 0.095, 0.045, tall - 0.14, 0.06, g.frame);
            b(sash, mid + e * (tall / 2 - 0.09), -reveal + 0.095, own - 0.12, 0.045, 0.06, g.frame);
          }
          use("steel");
          b(sash + own / 2 - 0.08, mid, -reveal + 0.14, 0.025, 0.13, 0.03, zinc);
        }
        if (masonry === "brick") {
          use("concrete");
          b(u, high + 0.09, 0.012, wide + 0.36, 0.18, 0.03, 0xb9b4a6);
        }
      });
    }
  }
}

/** Rainwater: a box at the eaves and a pipe to the ground. */
function downpipe(s: Structure, { at, b }: Wall, u: number, top: number, colour: number) {
  s.use("steel");
  s.noShadow(() => {
    s.pipe(at(u, 0.16, 0.1), at(u, top - 0.2, 0.1), 0.045, colour);
    b(u, top - 0.12, 0.12, 0.26, 0.24, 0.2, colour);
  });
  s.near(() => {
    for (let y = 1; y < top - 0.5; y += 1.8) {
      b(u, y, 0.06, 0.17, 0.05, 0.12, colour);
      s.pipe(at(u, y - 0.02, 0.1), at(u, y + 0.1, 0.1), 0.055, colour);
    }
    s.pipe(at(u, 0.2, 0.1), at(u, 0.1, 0.24), 0.045, colour);
  });
}

/** A plain door for staff, with everything that a hand touches. */
function serviceDoor(s: Structure, { b, at }: Wall, u: number, colour: T.ColorRepresentation) {
  const { use } = s;
  s.noShadow(() => {
    use("paint");
    b(u, 1.22, 0.03, 1.2, 2.2, 0.1, dark);
    b(u, 1.19, 0.065, 1, 2.08, 0.08, colour);
    use("concrete");
    b(u, 0.13, 0.5, 1.6, 0.1, 1, trim);
  });
  s.near(() => {
    use("steel");
    b(u, 0.32, 0.108, 0.94, 0.3, 0.008, zinc);
    b(u - 0.4, 1.2, 0.112, 0.05, 0.22, 0.016, zinc);
    s.pipe(at(u - 0.4, 1.22, 0.15), at(u - 0.27, 1.22, 0.15), 0.011, zinc);
    b(u + 0.25, 2.17, 0.13, 0.26, 0.06, 0.07, zinc);
    for (const y of [0.4, 1.2, 2]) b(u + 0.5, y, 0.11, 0.03, 0.11, 0.02, zinc);
    use("paint");
    b(u, 1.75, 0.108, 0.26, 0.09, 0.006, white);
    b(u, 2.5, 0.09, 0.3, 0.16, 0.12, white);
  });
  s.lamp(0.35, ...at(u, 2.41, 0.1), 0.24, 0.03, 0.1, warm);
}

/** A louvre, a lamp, an alarm and other things that end up on every wall. */
function clutter(s: Structure, { b, at }: Wall, length: number, top: number) {
  s.near(() => {
    const { use } = s;
    for (const [u, y] of [
      [length * 0.18, 0.62],
      [-length * 0.34, 0.62],
    ]) {
      use("steel");
      b(u, y, 0.02, 0.62, 0.36, 0.04, zinc);
      for (let i = 0; i < 6; i++) b(u, y - 0.13 + i * 0.052, 0.045, 0.54, 0.012, 0.05, 0x7d8588, 0, 0.6);
    }
    use("paint");
    b(length * 0.46, top - 0.75, 0.07, 0.34, 0.3, 0.12, 0xe7c93a);
    b(length * 0.46, top - 0.9, 0.08, 0.2, 0.05, 0.1, 0x2468a8);
    b(-length * 0.44, 1.25, 0.12, 0.5, 0.62, 0.22, white);
    use("steel");
    s.pipe(at(-length * 0.44, 0.1, 0.08), at(-length * 0.44, 0.95, 0.08), 0.02, 0xd8b52a);
    // A camera on its arm.
    s.pipe(at(-length * 0.47, top - 0.55, 0), at(-length * 0.47, top - 0.55, 0.28), 0.02, white);
    b(-length * 0.47, top - 0.6, 0.36, 0.1, 0.1, 0.26, white, 0, 0.3);
  });
}

function flatRoof(s: Structure, p: Plot, w: number, d: number, height: number, plant: boolean, colour: string) {
  const { box: b, use } = s,
    { kind, level } = p.row,
    gym = kind === "gym",
    light = level > 3,
    { wear } = s;
  // Nobody cleans a roof. Dust stays where the rain has stood.
  s.wear = Math.max(wear, 0.4);
  use("concrete");
  b(0, height + 0.04, 0, w + 0.3, 0.24, d + 0.3, light ? 0xaeafa9 : 0x7e8487);
  s.wear = wear;
  // The upstand hides the roof from the ground, and its metal cap throws off the rain.
  for (const e of [-1, 1]) {
    use("paint");
    b(0, height + 0.1, e * (d / 2 + 0.2), w + 0.8, 0.62, 0.4, colour);
    b(e * (w / 2 + 0.2), height + 0.1, 0, 0.4, 0.62, d + 0.02, colour);
    use("steel");
    b(0, height + 0.44, e * (d / 2 + 0.2), w + 0.9, 0.07, 0.52, zinc);
    b(e * (w / 2 + 0.2), height + 0.44, 0, 0.52, 0.07, d - 0.1, zinc);
  }
  use("steel");
  s.noShadow(() => {
    for (let x = -w * 0.48; x < w * 0.49; x += 1.55) b(x, height + 0.165, 0, 0.05, 0.03, d + 0.1, light ? 0x92948f : 0x6d7376);
  });
  if (gym) {
    // Rooflights over the hall.
    for (let i = 0; i < 4; i++) {
      const x = (i - 1.5) * w * 0.215,
        rw = w * 0.19,
        rd = d * 0.42;
      use("steel");
      b(x, height + 0.32, -d * 0.17, rw + 0.24, 0.34, rd + 0.24, trim);
      // Milky panes between bars.
      s.noShadow(() => {
        use("paint");
        b(x, height + 0.53, -d * 0.17, rw, 0.1, rd, 0xb9c6c9);
        use("steel");
        const n = Math.round(rd / 1.25),
          m = Math.round(rw / 1.9);
        for (let k = 0; k <= n; k++) b(x, height + 0.57, -d * 0.17 + rd * (k / n - 0.5), rw + 0.1, 0.09, 0.07, 0x8b9498);
        for (let k = 0; k <= m; k++) b(x + rw * (k / m - 0.5), height + 0.575, -d * 0.17, 0.07, 0.09, rd + 0.1, 0x8b9498);
      });
    }
  } else if (light && plant) {
    const across = Math.floor((w * 0.86) / 1.08),
      rows = Math.floor((d * 0.46) / 1.95),
      start = -d * 0.41;
    for (let r = 0; r < rows; r++) {
      const z = start + r * 1.95 + 0.9;
      use("steel");
      for (const e of [-1, 1]) b(0, height + 0.4 + e * 0.11, z - e * 0.55, across * 1.08, 0.05, 0.05, zinc);
      for (let i = 0; i < across; i++) {
        const x = (i - (across - 1) / 2) * 1.08;
        use("steel");
        b(x, height + 0.5, z, 1.05, 0.035, 1.68, 0x9ba2a6, 0, 0, 0.2);
        s.noShadow(() => {
          use("glass");
          b(x, height + 0.512, z, 0.99, 0.035, 1.62, 0x14202f, 0, 0, 0.2);
        });
        s.near(() => {
          use("steel");
          for (let k = 1; k < 3; k++) b(x + (k / 3 - 0.5) * 0.99, height + 0.515, z, 0.008, 0.035, 1.6, 0x5b6b7c, 0, 0, 0.2);
          for (let k = 1; k < 3; k++) {
            const along = (k / 3 - 0.5) * 1.62;
            b(x, height + 0.515 - along * 0.199, z + along * 0.98, 0.98, 0.035, 0.008, 0x5b6b7c, 0, 0, 0.2);
          }
        });
      }
    }
  }
  if (!plant) return;
  // One cooler for each level.
  for (let n = 0; n < level; n++) {
    const x = -w * 0.37 + n * 1.6,
      z = d * 0.28,
      y = height + 0.16;
    use("rubber");
    for (const e of [-1, 1]) b(x + e * 0.5, y + 0.04, z, 0.14, 0.1, 1.3, 0x35383b);
    use("paint");
    b(x, y + 0.36, z, 1.3, 0.56, 1.3, 0xd3d5d0);
    use("steel");
    s.noShadow(() => {
      for (const e of [-1, 1]) {
        b(x, y + 0.37, z + e * 0.65, 1.1, 0.42, 0.02, 0x3a4145);
        b(x + e * 0.65, y + 0.37, z, 0.02, 0.42, 1.1, 0x3a4145);
      }
      s.pipe([x, y + 0.6, z], [x, y + 0.721, z], 0.52, 0x33393d);
    });
    s.near(() => {
      for (const e of [-1, 1])
        for (let i = 0; i < 9; i++) {
          b(x, y + 0.19 + i * 0.045, z + e * 0.665, 1.1, 0.008, 0.03, 0xb9bdba);
          b(x + e * 0.665, y + 0.19 + i * 0.045, z, 0.03, 0.008, 1.1, 0xb9bdba);
        }
      for (let i = 0; i < 6; i++) b(x, y + 0.717, z, 1, 0.012, 0.02, 0xa9aeac, (i * Math.PI) / 6);
      s.pipe([x + 0.45, y + 0.2, z - 0.6], [x + 0.45, y + 0.06, z - 1.1], 0.03, 0x1f2224);
    });
  }
  // Hatch, soil vents and a cable tray between the machines.
  use("paint");
  b(w * 0.3, height + 0.36, d * 0.33, 1, 0.4, 1, zinc);
  b(w * 0.3, height + 0.58, d * 0.33, 1.1, 0.06, 1.1, trim);
  use("steel");
  b(-w * 0.37 + level * 0.8, height + 0.2, d * 0.28 - 1.15, level * 1.6 + 1, 0.08, 0.26, zinc);
  for (const [x, z, r] of [
    [w * 0.12, d * 0.36, 0.07],
    [w * 0.17, d * 0.31, 0.05],
    [w * 0.41, -d * 0.02, 0.09],
  ]) {
    s.noShadow(() => {
      s.pipe([x, height, z], [x, height + 0.7, z], r, 0x6c7276);
      s.pipe([x, height + 0.7, z], [x, height + 0.78, z], r * 1.7, 0x5c6266);
    });
  }
}

function pitchedRoof(s: Structure, w: number, d: number, height: number, tiled: boolean, masonry: Surface, wall: number) {
  const { box: b, use } = s,
    slope = 0.21,
    rise = Math.tan(slope),
    eaves = height + 0.36,
    colour = tiled ? 0x6d4a3f : steel;
  const top = eaves + rise * (d / 2);
  // Gable ends close the space below the slopes.
  for (const e of [-1, 1]) {
    const gable = new T.Shape([
      new T.Vector2(-d / 2, height - 0.1),
      new T.Vector2(d / 2, height - 0.1),
      new T.Vector2(0, height + rise * (d / 2) + 0.2),
    ]);
    s.noShadow(() => s.shape(new T.ShapeGeometry(gable).rotateY((e * Math.PI) / 2).translate((e * w) / 2, 0, 0), masonry, wall));
  }
  use(tiled ? "rooftile" : "cladding");
  const length = (d / 2 + 0.55) / Math.cos(slope);
  for (const e of [-1, 1])
    b(0, top - (rise * (d / 2 + 0.55)) / 2 + 0.06, (e * (d / 2 + 0.55)) / 2, w + 0.9, 0.16, length, colour, 0, 0, slope * e);
  s.noShadow(() => {
    for (const e of [-1, 1]) {
      // Fascia, soffit and gutter along the eaves.
      const edge = e * (d / 2 + 0.52),
        y = top - rise * (d / 2 + 0.52);
      use("paint");
      b(0, y - 0.1, edge, w + 0.86, 0.24, 0.05, white);
      b(0, y - 0.2, e * (d / 2 + 0.26), w + 0.86, 0.04, 0.52, white);
      use("steel");
      s.pipe([-w / 2 - 0.46, y - 0.03, edge + e * 0.09], [w / 2 + 0.46, y - 0.03, edge + e * 0.09], 0.075, dark);
      // Boards on the slope of both gables.
      use("paint");
      for (const k of [-1, 1])
        b(
          k * (w / 2 + 0.44),
          top - (rise * (d / 2 + 0.55)) / 2 - 0.02,
          (e * (d / 2 + 0.55)) / 2,
          0.05,
          0.26,
          length,
          white,
          0,
          0,
          slope * e,
        );
      if (!tiled) {
        use("steel");
        for (let x = -w / 2; x <= w / 2; x += 0.6)
          b(x, top - (rise * (d / 2 + 0.55)) / 2 + 0.16, (e * (d / 2 + 0.55)) / 2, 0.03, 0.05, length, 0x52636f, 0, 0, slope * e);
      }
    }
    use(tiled ? "rooftile" : "steel");
    s.pipe([-w / 2 - 0.45, top + 0.1, 0], [w / 2 + 0.45, top + 0.1, 0], 0.13, tiled ? 0x7b5244 : trim);
    use("steel");
    for (const x of [-w * 0.3, w * 0.08, w * 0.34]) {
      const z = -d * 0.2,
        y = top - rise * d * 0.2;
      s.pipe([x, y, z], [x, y + 0.5, z], 0.07, 0x5b6165);
      s.pipe([x, y + 0.5, z], [x, y + 0.58, z], 0.12, 0x4d5357);
    }
  });
}

/** Glass doors in a deep portal, under a canopy that carries the name. */
function entrance(s: Structure, front: Wall, u: number, label: string, signWidth: number, plan: Club, shop: boolean, shopWidth: number) {
  const { use } = s,
    { b, at, pipe } = front,
    wide = shop ? 4.4 : 3.3,
    portal = shop ? 5.4 : 5,
    out = 0.75;
  use("cladding");
  for (const e of [-1, 1]) b(u + (e * (portal + wide)) / 4, 1.95, out / 2 - 0.1, (portal - wide) / 2, 3.6, out + 0.2, steel);
  b(u, 3.42, out / 2 - 0.1, wide, 0.66, out + 0.2, steel);
  const leaf = 1.05;
  s.noShadow(() => {
    use("glass");
    b(u, 1.62, 0.36, wide, 2.96, 0.06, glass);
    use("steel");
    for (const x of [-wide / 2 + 0.04, -leaf, 0, leaf, wide / 2 - 0.04]) b(u + x, 1.62, 0.41, 0.075, 2.96, 0.09, dark);
    for (const y of [0.2, 2.4, 3.06]) b(u, y, 0.41, wide, y === 2.4 ? 0.12 : 0.08, 0.09, dark);
    use("rubber");
    b(u, 0.172, 1.35, 2.6, 0.02, 1.3, 0x32363a);
  });
  s.near(() => {
    use("steel");
    for (const e of [-1, 1]) {
      pipe([u + e * 0.13, 0.95, 0.53], [u + e * 0.13, 1.75, 0.53], 0.017, 0xc6cbcd);
      for (const y of [1, 1.7]) pipe([u + e * 0.13, y, 0.44], [u + e * 0.13, y, 0.53], 0.011, 0xc6cbcd);
      b(u + (e * leaf) / 2, 0.34, 0.45, leaf - 0.12, 0.22, 0.012, 0xb9bfc1);
      b(u + (e * leaf) / 2, 2.31, 0.48, 0.34, 0.055, 0.07, 0xc6cbcd);
      // Dots on the glass, so that nobody walks into it.
      for (let i = 0; i < 6; i++) b(u + (e * leaf) / 2 + (i - 2.5) * 0.13, 1.45, 0.394, 0.035, 0.035, 0.004, white);
    }
    for (let i = 0; i < 12; i++) b(u, 0.184, 0.76 + i * 0.1, 2.5, 0.006, 0.025, 0x565c60);
    use("paint");
    b(u + wide / 2 + 0.32, 1.35, out + 0.03, 0.13, 0.2, 0.05, 0x1c2226);
    b(u + wide / 2 + 0.32, 1.4, out + 0.057, 0.09, 0.06, 0.006, 0x86a6b8);
  });
  for (const e of [-1, 1]) s.lamp(0.55, ...at(u + e * (wide / 2 + 0.42), 2.25, out + 0.05), 0.1, 0.34, 0.09, warm);

  const cw = shop ? shopWidth : Math.max(6, signWidth + 0.4),
    y = shop ? 4.18 : 3.48,
    deep = shop ? 3.4 : 3.3,
    mid = deep / 2 + 0.05;
  use("concrete");
  b(shop ? 0 : u, y, mid, cw, 0.16, deep, pale);
  use(shop ? "paint" : "steel");
  const edge = shop ? plan.primary : dark;
  b(shop ? 0 : u, y + 0.02, deep + 0.05, cw + 0.1, 0.3, 0.1, edge);
  for (const e of [-1, 1]) b((shop ? 0 : u) + (e * cw) / 2, y + 0.02, mid, 0.1, 0.3, deep, edge);
  use("timber");
  b(shop ? 0 : u, y - 0.095, mid, cw - 0.12, 0.04, deep - 0.1, 0xb98d62);
  use("steel");
  for (const e of [-1, 1]) {
    const x = (shop ? 0 : u) + e * (cw / 2 - 0.4);
    s.noShadow(() => pipe([x, 0.1, deep - 0.35], [x, y - 0.08, deep - 0.35], 0.075, shop ? steel : dark));
    s.near(() => {
      pipe([x, 0.14, deep - 0.35], [x, 0.19, deep - 0.35], 0.15, zinc);
      pipe([x, y - 0.2, deep - 0.35], [x, y - 0.1, deep - 0.35], 0.11, zinc);
    });
  }
  s.lamp(0.7, ...at(u, y - 0.12, 2.1), 4.6, 0.025, 0.14, warm);
  s.near(() => {
    for (let x = -cw / 2 + 0.8; x < cw / 2; x += 1.3)
      for (const o of [0.8, deep - 0.6]) s.lamp(0.9, ...at((shop ? 0 : u) + x, y - 0.118, o), 0.13, 0.02, 0.13, warm);
  });
  // The name stands on the front edge, where nothing covers it.
  const foot = y + 0.17;
  use("steel");
  b(u, foot + 0.55, deep - 0.02, signWidth + 0.12, 1.14, 0.12, dark);
  for (const e of [-1, 1]) b(u + e * signWidth * 0.36, foot + 0.3, deep - 0.5, 0.06, 0.9, 0.06, dark, 0, 0.9);
  s.sign(label, ...at(u, foot + 0.55, deep + 0.05), signWidth, 1.02, plan.primary);
}

/** Table with a parasol and four chairs. */
function terrace(s: Structure, x: number, y: number, z: number, turn: number, colour: T.ColorRepresentation) {
  const { box: b, use } = s;
  use("steel");
  s.pipe([x, y, z], [x, y + 2.45, z], 0.025, 0xc9cdcf);
  s.pipe([x, y, z], [x, y + 0.07, z], 0.3, 0x4a5054);
  use("timber");
  s.pipe([x, y + 0.72, z], [x, y + 0.76, z], 0.5, 0xa87b4f);
  const shade = new T.ConeGeometry(1.45, 0.5, 8, 1, true);
  (shade.attributes.uv as T.BufferAttribute).applyMatrix3(new T.Matrix3().makeScale(8, 1.5));
  s.shape(shade.translate(x, y + 2.32, z), "fabric", colour, 0);
  const under = new T.ConeGeometry(1.44, 0.48, 8, 1, true).scale(-1, 1, 1);
  s.shape(under.translate(x, y + 2.3, z), "fabric", colour, 0);
  for (let i = 0; i < 4; i++) {
    const a = turn + (i * Math.PI) / 2,
      cx = x + Math.sin(a) * 0.86,
      cz = z + Math.cos(a) * 0.86;
    use("timber");
    b(cx, y + 0.45, cz, 0.42, 0.04, 0.42, 0xa87b4f, a);
    b(x + Math.sin(a) * 1.07, y + 0.72, z + Math.cos(a) * 1.07, 0.42, 0.3, 0.035, 0xa87b4f, a, 0, 0.12);
    s.near(() => {
      use("steel");
      for (const e of [-0.18, 0.18])
        for (const k of [-0.18, 0.18]) {
          const lx = cx + Math.cos(a) * e + Math.sin(a) * k,
            lz = cz - Math.sin(a) * e + Math.cos(a) * k;
          s.pipe([lx, y, lz], [lx, y + (k > 0 ? 0.86 : 0.44), lz], 0.012, 0x3b4145);
        }
    });
  }
}

function building(s: Structure, p: Plot, plan: Club) {
  const { kind, level, name } = p.row,
    { box: b, use } = s;
  const colour = plan.primary;
  const guest = kind === "guest_house",
    office = kind === "office",
    medical = kind === "medical_centre",
    gym = kind === "gym",
    cafe = kind === "canteen",
    shop = kind === "club_shop",
    lockers = kind === "locker_room";
  const floors = 1 + (guest || office ? Math.floor(level / 2) : medical && level >= 4 ? 1 : 0);
  const h = gym ? 6 + level * 0.65 : shop ? 5.6 : 4.5,
    height = h * floors;
  const w = p.width * (0.45 + 0.076 * level),
    d = p.depth * (0.46 + 0.057 * level);
  const modern = level >= 3;
  const wall = !modern ? 0x9c6451 : medical ? 0xdfe1da : 0xc3c4c0,
    masonry = !modern ? "brick" : gym ? "cladding" : "render";
  const frame = modern ? dark : white;
  use("paving");
  b(0, 0.07, 0, w + 3, 0.18, d + 3, 0xa6a49b);
  b(0, 0.06, (p.depth + d) / 4, 5, 0.14, (p.depth - d) / 2, trim);
  use(masonry);
  b(0, height / 2, 0, w - 2 * reveal, height, d - 2 * reveal, wall);

  const entry = shop ? 0 : -w * 0.17,
    fins: Range = [w * 0.37 - 0.2, w * 0.37 + 2.1],
    tower = office && modern;
  const front = wallOf(s, 0, d / 2),
    back = wallOf(s, Math.PI, d / 2),
    sides = [wallOf(s, Math.PI / 2, w / 2), wallOf(s, -Math.PI / 2, w / 2)];
  const glazing = {
    sill: lockers ? h * 0.52 : shop ? 0.45 : h * 0.225,
    head: lockers ? h * 0.78 : shop ? 3.3 : h * 0.775,
    gap: modern && !lockers ? 0.14 : 0.8,
    frame,
  };
  const bays = Math.max(3, Math.floor(w / 3));
  const door: Range = [entry - 2.6, entry + 2.6];
  const blind: Range[] = [...(tower ? [] : [fins]), ...(medical ? [[w * 0.22 - 1.6, w * 0.22 + 1.6] as Range] : [])];
  facade(s, front, w, floors, h, masonry, wall, { ...glazing, bays, solid: [door], blind });
  facade(s, back, w, floors, h, masonry, wall, { ...glazing, bays, sill: h * 0.3, solid: [[-w * 0.3 - 0.8, -w * 0.3 + 0.8]] });
  for (const side of sides)
    facade(s, side, d - 2 * reveal, floors, h, masonry, wall, {
      ...glazing,
      bays: Math.max(2, Math.floor(d / 3.6)),
      gap: 0.8,
      sill: h * 0.3,
      solid: [],
    });

  use(modern ? "concrete" : "brick");
  for (const e of [-1, 1]) {
    b(0, 0.32, e * (d / 2 + 0.02), w + 0.1, 0.4, 0.06, modern ? 0x6f7476 : 0x6b4a42);
    b(e * (w / 2 + 0.02), 0.32, 0, 0.06, 0.4, d, modern ? 0x6f7476 : 0x6b4a42);
  }
  s.noShadow(() => {
    use("concrete");
    for (let f = 1; f < floors; f++)
      for (const e of [-1, 1]) {
        b(0, f * h - 0.1, e * (d / 2 + 0.03), w + 0.12, 0.22, 0.12, trim);
        b(e * (w / 2 + 0.03), f * h - 0.1, 0, 0.12, 0.22, d, trim);
      }
    // Corner trims of the insulated wall.
    use("steel");
    if (modern) for (const e of [-1, 1]) for (const k of [-1, 1]) b((e * w) / 2, height / 2, (k * d) / 2, 0.1, height - 0.4, 0.1, trim);
  });
  for (const wall of [front, back])
    for (const e of [-1, 1]) downpipe(s, wall, e * (w / 2 - 0.3), height + (guest || lockers ? 0.1 : -0.25), dark);
  serviceDoor(s, back, -w * 0.3, modern ? 0x54656f : colour);
  clutter(s, back, w, height);
  clutter(s, sides[level % 2], d, height);

  if (guest || lockers) {
    use("paint");
    for (const e of [-1, 1]) {
      b(0, height - 0.2, e * (d / 2 + 0.03), w + 0.1, 0.4, 0.08, colour);
      b(e * (w / 2 + 0.03), height - 0.2, 0, 0.08, 0.4, d, colour);
    }
    pitchedRoof(s, w, d, height, !modern, masonry, wall);
  } else flatRoof(s, p, w, d, height, true, colour);

  if (guest)
    for (let f = 1; f < floors; f++)
      for (const [side, blocked] of [
        [front, fins],
        [back, null],
      ] as const)
        for (let k = 0; k < bays; k++) {
          const pitch = (w - 1.2) / bays,
            u = (k + 0.5) * pitch + 0.6 - w / 2,
            y = f * h;
          if (blocked && u + pitch / 2 > blocked[0]) continue;
          use("concrete");
          side.b(u, y + 0.13, 0.72, pitch - 0.3, 0.2, 1.44, pale);
          use("steel");
          side.b(u, y + 1.22, 1.4, pitch - 0.3, 0.05, 0.07, dark);
          s.noShadow(() => {
            side.b(u, y + 0.34, 1.4, pitch - 0.3, 0.04, 0.05, dark);
            for (const e of [-1, 1]) {
              side.b(u + e * (pitch / 2 - 0.17), y + 0.72, 1.4, 0.05, 1.02, 0.05, dark);
              side.b(u + e * (pitch / 2 - 0.17), y + 1.22, 0.72, 0.05, 0.05, 1.36, dark);
            }
            use("glass");
            side.b(u, y + 0.78, 1.4, pitch - 0.4, 0.82, 0.02, 0x9fb4b8);
          });
          use("steel");
          for (const e of [-1, 1]) {
            s.near(() => {
              for (let i = 1; i < 10; i++) side.b(u + e * (pitch / 2 - 0.17), y + 0.72, i * 0.14, 0.018, 0.98, 0.018, dark);
            });
          }
        }
  if (shop) {
    // Shop windows with shirts in the club colours behind the glass line.
    for (const e of [-1, 1]) {
      use("paint");
      front.b(e * w * 0.29, 1.2, 1, 2.25, 1.9, 0.12, colour);
      use("steel");
      for (const k of [-1, 1]) front.b(e * w * 0.29 + k * 1.05, 0.65, 1, 0.07, 1.1, 0.07, dark);
      front.b(e * w * 0.29, 2.18, 1, 2.33, 0.07, 0.16, dark);
      s.near(() => {
        use("fabric");
        for (const k of [-0.55, 0.55]) {
          front.b(e * w * 0.29 + k, 1.25, 1.075, 0.5, 0.72, 0.03, plan.secondary);
          for (const j of [-1, 1]) front.b(e * w * 0.29 + k + j * 0.31, 1.44, 1.075, 0.22, 0.3, 0.03, plan.secondary, j * 0.55);
        }
      });
    }
  }
  use("paving");
  b(entry * 0.5, 0.077, d * 0.5 + 2.1, Math.abs(entry) + 5, 0.19, 4.5, trim);
  if (!cafe)
    for (const end of [-1, 1]) {
      const x = end * w * 0.36,
        pw = w * 0.19;
      use("concrete");
      b(x, 0.5, d * 0.5 + 2, pw, 0.83, 1.25, modern ? 0x7c8386 : 0x8d8a82);
      b(x, 0.9, d * 0.5 + 2, pw + 0.08, 0.07, 1.33, trim);
      s.hedge({ x, y: 1.17, z: d * 0.5 + 2, width: w * 0.18, height: 0.74, depth: 1.11, colour: 0x3d5a2e });
    }
  s.pool({ x: entry, z: d / 2 + 2.1, height: 3.3, spread: [2, 0.3], reach: 9, colour: warm, power: 1.1 });
  // What the windows spill around the house.
  s.pool({ x: 0, z: 0, height, spread: [w / 2, d / 2], reach: 7, colour: warm, power: 0.1 });
  entrance(s, front, entry, shop ? plan.club : name, Math.min(w * 0.7, 9), plan, shop, w);

  if (!tower) {
    use(modern ? "timber" : "paint");
    const tall = height - 0.55;
    for (let i = 0; i < 6; i++) front.b(w * 0.37 + i * 0.37, tall / 2 + 0.45, 0.14, 0.14, tall - 0.4, 0.28, modern ? 0xac805a : colour);
    use("steel");
    front.b((fins[0] + fins[1]) / 2 - 0.03, tall / 2 + 0.45, 0.01, 2.2, tall - 0.3, 0.03, dark);
  }
  if (medical) {
    const y = height * 0.55;
    use("steel");
    front.b(w * 0.22, y, 0.1, 3.08, 3.08, 0.2, zinc);
    use("paint");
    front.b(w * 0.22, y, 0.17, 2.96, 2.96, 0.1, white);
    for (const k of [0, 1]) front.b(w * 0.22, y, 0.23, k ? 0.7 : 2.2, k ? 2.2 : 0.7, 0.06, 0x158564);
  }
  if (cafe) {
    use("timber");
    b(0, 0.13, d / 2 + 3, w, 0.16, 5.5, 0xb18d67);
    s.near(() => {
      for (let z = 0.35; z < 5.5; z += 0.146) b(0, 0.2115, d / 2 + z, w, 0.004, 0.008, 0x3a2d20);
    });
    for (let x = 2; x < w * 0.47; x += 4) terrace(s, x, 0.21, d / 2 + 3.7, x, pale);
    use("timber");
    for (const x of [-w * 0.42, w * 0.47]) {
      b(x, 0.5, d / 2 + 4.6, 0.7, 0.6, 1.7, 0x8c6844);
      s.hedge({ x, y: 1, z: d / 2 + 4.6, width: 0.62, height: 0.6, depth: 1.62, colour: 0x3d5a2e });
    }
  }
  if (tower) {
    // A glazed staircase through all floors, with a floor line at each level.
    const tw = w * 0.25,
      x = w * 0.38,
      top = height * 1.12,
      half = d / 2 + 0.46;
    use("glass");
    b(x, top / 2, 0, tw, top - 0.3, d + 0.92, glass);
    use("cladding");
    b(x, top - 0.09, 0, tw + 0.16, 0.18, d + 1.08, 0x8d9498);
    use("concrete");
    b(x, 0.3, 0, tw + 0.06, 0.4, d + 0.98, 0x6f7476);
    s.noShadow(() => {
      use("steel");
      for (const e of [-1, 1]) {
        const n = Math.round(tw / 1.3),
          m = Math.round((d + 0.92) / 1.6);
        for (let i = 0; i <= n; i++) b(x + (i / n - 0.5) * tw, top / 2, e * half, 0.07, top, 0.16, white);
        for (let i = 1; i < m; i++) b(x + (e * tw) / 2, top / 2, (i / m - 0.5) * 2 * half, 0.16, top, 0.07, white);
        for (let f = 1; f <= floors; f++) {
          b(x, f * h, e * half, tw, 0.5, 0.09, 0x3b4a55);
          b(x + (e * tw) / 2, f * h, 0, 0.09, 0.5, 2 * half, 0x3b4a55);
        }
      }
    });
    for (const e of [-1, 1])
      s.near(() => {
        for (let y = 1.5; y < top; y += 1.5) {
          b(x, y, e * half, tw, 0.05, 0.12, white);
          b(x + (e * tw) / 2, y, 0, 0.12, 0.05, 2 * half, white);
        }
      });
  }
}

export function asset(s: Structure, p: Plot, plan: Club) {
  if (!p.row.level) {
    // Empty, selectable land. No speculative building or equipment.
    s.use("lawn");
    s.box(0, 0.04, 0, p.width * 0.91, 0.1, p.depth * 0.91, 0x7f7c49);
    s.use("concrete");
    for (const x of [-1, 1]) for (const z of [-1, 1]) s.box(x * p.width * 0.45, 0.57, z * p.depth * 0.45, 0.22, 1.1, 0.22, trim);
  } else if (p.row.kind === "team_bus") coach(s, p, plan);
  else if (p.row.kind === "training_equipment") drills(s, p);
  else building(s, p, plan);
}
