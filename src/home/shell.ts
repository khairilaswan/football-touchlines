import * as T from "three";
import type { Point } from "../facilities/estate/architecture";
import type { Glow } from "../facilities/estate/roomLight";
import { cupboards, curtains, features, floors, paints, worktops } from "./looks";
import { counter, facing, roomAt, stretches, yawOf, type Hole, type HomePlan, type Kitchen, type Room, type Span, type Stretch, type Wall } from "./plans";
import { Bench } from "./shapes";
import type { HomeLook, RoomLook } from "./types";

// Everything that is built in: floors, walls, ceilings, windows, doors and
// the kitchen. Each of the outer walls and the ceiling is a part of its own,
// so that somebody who looks in from above sees past them.

export type Part = "n" | "e" | "s" | "w" | "ceiling" | "inner" | "floor";
type Rect = [from: number, to: number, low: number, high: number];

const white = 0xefece4,
  dark = 0x26292d;
const mix = (a: T.ColorRepresentation, b: T.ColorRepresentation, k: number) => new T.Color(a).lerp(new T.Color(b), k);

/** What is left of a wall beside, below and above its holes. */
export function cut(span: Span, height: number, holes: Hole[]): Rect[] {
  const found: Rect[] = [];
  let from = span[0];
  for (const { span: hole, low, high } of holes.filter((h) => h.kind !== "door").sort((a, b) => a.span[0] - b.span[0])) {
    const [a, b] = [Math.max(hole[0], span[0]), Math.min(hole[1], span[1])];
    if (a > from) found.push([from, a, 0, height]);
    if (low > 0) found.push([a, b, 0, low]);
    if (high < height) found.push([a, b, high, height]);
    from = b;
  }
  if (span[1] > from) found.push([from, span[1], 0, height]);
  return found;
}

/** Modern homes have dark window frames. */
const modern = (plan: HomePlan) => plan.id === "city_flat" || plan.id === "villa" || (plan.office ?? 0) > 2;

/** Boxes on a wall of a room: `at` along it, `off` metres into the room. */
function against(b: Bench, { wall, face, side }: Pick<Stretch, "wall" | "face" | "side">) {
  const inward = side === "n" || side === "w" ? 1 : -1;
  return (at: number, y: number, off: number, width: number, height: number, thick: number, colour: T.ColorRepresentation) =>
    wall.along === "x"
      ? b.s.box(at, y, face + inward * off, width, height, thick, colour)
      : b.s.box(face + inward * off, y, at, thick, height, width, colour);
}

export function buildPart(b: Bench, part: Part, plan: HomePlan, look: HomeLook, club: { primary: string; secondary: string }) {
  const of = (room: Room) => look.rooms.find((r) => r.room === room.id)!;
  if (part === "floor") {
    for (const room of plan.rooms) floor(b, room, of(room).floor);
    thresholds(b, plan);
    if (plan.kitchen) kitchen(b, plan.kitchen, plan, look);
    return;
  }
  if (part === "ceiling") return ceiling(b, plan);
  const mine = (w: Wall) => (part === "inner" ? !w.outer : w.outer === part);
  for (const wall of plan.walls.filter(mine)) core(b, wall, plan);
  for (const s of stretches(plan)) {
    if (!mine(s.wall)) continue;
    skin(b, s, of(s.room), plan, club);
    for (const hole of s.holes) {
      if (hole.kind === "gap") architrave(b, s, hole);
      else if (hole.kind === "door") shut(b, s, hole, plan);
      else dress(b, s, hole, of(s.room), club);
    }
  }
}

function core(b: Bench, wall: Wall, plan: HomePlan) {
  const { along, at, span, thick, holes } = wall,
    put = (from: number, to: number, low: number, high: number, deep = thick, off = 0, colour: T.ColorRepresentation = white) =>
      along === "x"
        ? b.s.box((from + to) / 2, (low + high) / 2, at + off, to - from, high - low, deep, colour)
        : b.s.box(at + off, (low + high) / 2, (from + to) / 2, deep, high - low, to - from, colour);
  b.s.use("paint");
  for (const [from, to, low, high] of cut(span, plan.height, holes)) put(from, to, low, high);
  // Windows: a frame in the outer half of the wall, and bars between the panes
  const slim = modern(plan),
    metal = slim ? 0x2b2e32 : 0xf1efe9,
    out = wall.outer === "n" || wall.outer === "w" ? -1 : 1;
  for (const { kind, span: [from, to], low, high } of holes) {
    if (kind !== "window" && kind !== "glass") continue;
    const bar = slim ? 0.05 : 0.065,
      off = out * 0.06,
      panes = Math.max(1, Math.round((to - from) / (kind === "glass" ? 1.15 : 0.85))),
      base = Math.max(low, 0.012);
    b.s.use("paint");
    put(from, to, high - bar, high, 0.08, off, metal);
    put(from, to, base, base + bar, 0.08, off, metal);
    for (let i = 0; i <= panes; i++) {
      const x = from + ((to - from) * i) / panes,
        shift = i === 0 ? bar / 2 : i === panes ? -bar / 2 : 0;
      put(x + shift - bar / 2, x + shift + bar / 2, base + bar, high - bar, 0.08, off, metal);
    }
    // Older houses have small panes above
    if (!slim && kind === "window" && high - low > 1.2) put(from + bar, to - bar, high - 0.44, high - 0.405, 0.05, off, metal);
    b.s.near(() => {
      b.s.use("steel");
      for (let i = 1; i < panes; i++) put(from + ((to - from) * i) / panes - 0.012, from + ((to - from) * i) / panes + 0.012, low + (kind === "glass" ? 1 : 0.4), low + (kind === "glass" ? 1.14 : 0.52), 0.02, off - out * 0.05, 0xa9aeb1);
    });
    if (kind === "window")
      b.s.noShadow(() => {
        b.s.use("paint");
        put(from - 0.04, to + 0.04, low - 0.03, low, thick / 2 + 0.05, -out * (thick / 4 + 0.025), slim ? 0xd8d6d0 : 0xf4f2ec);
      });
  }
}

/** Paint on a wall. Boxes have edges, and those would show around every door. */
function sheet(b: Bench, { wall, face, side }: Stretch, [from, to, low, high]: Rect, colour: T.ColorRepresentation) {
  const shape = new T.PlaneGeometry(to - from, high - low),
    { position, uv } = shape.attributes,
    [u, v] = [(from + to) / 2, (low + high) / 2],
    off = face + (side === "n" || side === "w" ? 0.006 : -0.006);
  for (let i = 0; i < position.count; i++) uv.setXY(i, position.getX(i) + u, position.getY(i) + v);
  b.add(shape, "paint", colour, wall.along === "x" ? [u, v, off] : [off, v, u], [0, yawOf(facing[side]), 0]);
}

function skin(b: Bench, s: Stretch, look: RoomLook, plan: HomePlan, club: { primary: string; secondary: string }) {
  const put = against(b, s),
    paint = paints[look.paint].colour!,
    rects = cut(s.span, plan.height, s.holes),
    finish = s.side === s.room.feature ? features[look.feature].name : "Plain paint";
  const cover = ([from, to, low, high]: Rect, colour: T.ColorRepresentation, thick = 0.006) => put((from + to) / 2, (low + high) / 2, thick / 2, to - from, high - low, thick, colour);
  b.s.noShadow(() => {
    if (finish === "Red brick" || finish === "White brick") {
      b.s.use("brick");
      for (const r of rects) cover(r, features[look.feature].colour!);
    } else if (finish === "Oak slats") {
      b.s.use("paint");
      for (const r of rects) cover(r, 0x1d1a18);
      b.s.use("timber");
      const pitch = 0.068;
      for (const [from, to, low, high] of rects)
        for (let x = Math.ceil(from / pitch) * pitch + 0.02; x < to - 0.02; x += pitch) put(x, (low + high) / 2, 0.016, 0.044, high - low, 0.02, features[look.feature].colour!);
    } else if (finish === "Club stripes") {
      const wide = 0.3;
      for (const [from, to, low, high] of rects)
        for (let i = Math.floor(from / wide); i * wide < to; i++) {
          const [a, c] = [Math.max(from, i * wide), Math.min(to, (i + 1) * wide)];
          if (c - a > 0.002) sheet(b, s, [a, c, low, high], i % 2 ? club.primary : club.secondary);
        }
    } else {
      for (const r of rects) sheet(b, s, r, paint);
    }
    if (finish === "Panelling") {
      const [top, tone] = [Math.min(1.12, plan.height), mix(paint, white, 0.45)];
      b.s.use("paint");
      for (const [from, to, low, high] of rects) {
        const upper = Math.min(high, top);
        if (upper - low < 0.05) continue;
        cover([from, to, low, upper], tone, 0.01);
        if (high > top - 0.01 && low < top) put((from + to) / 2, top + 0.012, 0.018, to - from, 0.045, 0.036, tone);
        const n = Math.max(1, Math.round((to - from) / 0.62)),
          wide = (to - from) / n,
          [v0, v1] = [low + 0.17, upper - 0.09];
        if (v1 - v0 < 0.15 || wide < 0.2) continue;
        for (let i = 0; i < n; i++) {
          const middle = from + (i + 0.5) * wide;
          for (const v of [v0, v1]) put(middle, v, 0.016, wide - 0.14, 0.022, 0.014, tone);
          for (const e of [-1, 1]) put(middle + (e * (wide - 0.162)) / 2, (v0 + v1) / 2, 0.016, 0.022, v1 - v0, 0.014, tone);
        }
      }
    }
    // Skirting, broken by every opening that starts at the floor, and a line under the ceiling
    b.s.use("paint");
    const open = s.holes.filter((h) => h.low === 0).map((h) => ({ ...h, kind: "gap" as const, span: h.kind === "door" ? ([h.span[0] - 0.07, h.span[1] + 0.07] as Span) : h.span }));
    if (finish !== "Oak slats") for (const [from, to, low] of cut(s.span, plan.height, open)) if (!low) put((from + to) / 2, 0.055, 0.013, to - from, 0.11, 0.018, white);
    put((s.span[0] + s.span[1]) / 2, plan.height - 0.03, 0.02, s.span[1] - s.span[0], 0.06, 0.04, white);
  });
}

function architrave(b: Bench, s: Stretch, { span: [from, to], high }: Hole) {
  const put = against(b, s);
  b.s.noShadow(() => {
    b.s.use("paint");
    for (const x of [from - 0.035, to + 0.035]) put(x, high / 2, 0.012, 0.07, high, 0.02, white);
    put((from + to) / 2, high + 0.035, 0.012, to - from + 0.14, 0.07, 0.02, white);
  });
}

function shut(b: Bench, s: Stretch, { span: [from, to], high }: Hole, plan: HomePlan) {
  const put = against(b, s),
    middle = (from + to) / 2,
    // The way out is the only door to the front. In an office it leads to the corridor, and is of oak.
    front = s.side === "s" && !plan.office,
    leafColour = plan.office ? 0x9a7650 : front ? (modern(plan) ? 0x34383d : 0x2f4a44) : 0xf1efe8;
  architrave(b, s, { kind: "gap", span: [from, to], low: 0, high });
  b.s.noShadow(() => {
    b.s.use(plan.office ? "timber" : "paint");
    put(middle, high / 2, 0.01, to - from - 0.008, high - 0.006, 0.014, leafColour);
    if (!plan.office && (!modern(plan) || !front))
      for (const [low, tall] of [[0.18, 0.62], [0.96, 0.98]])
        for (const e of [-1, 1]) {
          const x = middle + (e * (to - from)) / 4.4;
          for (const y of [low, low + tall]) put(x, y, 0.02, 0.29, 0.018, 0.01, leafColour);
          for (const k of [-1, 1]) put(x + k * 0.136, low + tall / 2, 0.02, 0.018, tall, 0.01, leafColour);
        }
    b.s.use("steel");
    put(to - 0.09, 1.03, 0.022, 0.045, 0.16, 0.008, 0xa9aeb1);
    put(to - 0.13, 1.06, 0.06, 0.13, 0.018, 0.018, 0xa9aeb1);
    if (front) put(middle, 0.92, 0.021, 0.26, 0.055, 0.008, 0xb08d4a);
  });
}

/** Curtains on both sides of a window. */
function dress(b: Bench, s: Stretch, { span: [from, to], low, high }: Hole, look: RoomLook, club: { primary: string }) {
  if (!look.curtain) return;
  const colour = curtains[look.curtain].colour ?? club.primary,
    rail = high + 0.09,
    // Down to the floor, unless the window is a high one.
    end = low > 0.95 ? low - 0.16 : 0.025,
    wide = Math.min(0.62, 0.2 + (to - from) * 0.1),
    inward = s.side === "n" || s.side === "w" ? 1 : -1;
  for (const e of [-1, 1]) {
    const edge = e < 0 ? Math.max(s.span[0] + 0.01, from - wide * 0.45) : Math.min(s.span[1] - 0.01, to + wide * 0.45),
      folds = Math.round(wide / 0.085),
      sheet = new T.PlaneGeometry(wide, rail - end, b.fine ? folds * 8 : folds * 3, 5),
      { position, uv } = sheet.attributes;
    for (let i = 0; i < position.count; i++) {
      const [x, y] = [position.getX(i), position.getY(i)],
        fall = 0.5 - y / (rail - end);
      position.setZ(i, 0.026 * Math.sin((x / wide) * folds * Math.PI * 2 + Math.sin(y * 2) * 0.5) * (0.75 + 0.4 * fall) + 0.008 * Math.sin(x * 23 + y * 3));
      uv.setXY(i, x * 1.6, y);
    }
    sheet.computeVertexNormals();
    const along = edge - (e * wide) / 2,
      off = s.face + inward * 0.09;
    b.add(sheet, "fabric", colour, s.wall.along === "x" ? [along, (rail + end) / 2, off] : [off, (rail + end) / 2, along], [0, s.side === "n" ? 0 : s.side === "s" ? Math.PI : s.side === "w" ? Math.PI / 2 : -Math.PI / 2, 0]);
  }
  const [a, c] = [Math.max(s.span[0] + 0.01, from - wide * 0.45 - 0.06), Math.min(s.span[1] - 0.01, to + wide * 0.45 + 0.06)],
    end3 = (x: number): Point => (s.wall.along === "x" ? [x, rail + 0.015, s.face + inward * 0.09] : [s.face + inward * 0.09, rail + 0.015, x]);
  b.s.noShadow(() => {
    b.s.pipe(end3(a), end3(c), 0.012, 0x2b2e32);
  });
}

function floor(b: Bench, { x: [x0, x1], z: [z0, z1] }: Room, kind: number) {
  const { colour, name } = floors[kind],
    { box, use } = b.s,
    { luck } = b;
  b.s.noShadow(() => {
    use("concrete");
    box((x0 + x1) / 2, -0.07, (z0 + z1) / 2, x1 - x0 + 0.1, 0.1, z1 - z0 + 0.1, 0x3b3a38);
    const slab = (a: number, c: number, e: number, f: number, tone: T.ColorRepresentation, k = 1) => {
      const [u0, u1, v0, v1] = [Math.max(a, x0), Math.min(c, x1), Math.max(e, z0), Math.min(f, z1)];
      if (u1 - u0 > 0.004 && v1 - v0 > 0.004) box((u0 + u1) / 2, -0.01, (v0 + v1) / 2, u1 - u0 - 0.002, 0.02, v1 - v0 - 0.002, b.shade(tone, k));
    };
    if (name.includes("carpet")) {
      use("fabric");
      box((x0 + x1) / 2, -0.01, (z0 + z1) / 2, x1 - x0, 0.022, z1 - z0, colour!);
    } else if (name.includes("tiles")) {
      // One slab for each tile. The surface called tile has joints of its own, for small ones on a wall.
      use(name.startsWith("Slate") ? "concrete" : "paint");
      const size = name.startsWith("Black") ? 0.4 : 0.6;
      for (let i = 0; x0 + i * size < x1; i++)
        for (let j = 0; z0 + j * size < z1; j++) {
          const odd = name.startsWith("Black") && (i + j) % 2;
          slab(x0 + i * size, x0 + (i + 1) * size, z0 + j * size, z0 + (j + 1) * size, odd ? 0x26282b : colour!, 0.93 + luck() * 0.12);
        }
    } else if (name.includes("herringbone")) {
      // In every row a board along x starts one board's width further on. The boards along z fill the rest.
      use("timber");
      const [w, n] = [0.12, 6],
        long = w * n;
      for (let i = -n; i * w < z1 - z0 + long; i++)
        for (let j = Math.floor((-i * w) / (2 * long)) - 1; i * w + j * 2 * long < x1 - x0; j++) {
          const [px, pz] = [x0 + i * w + j * 2 * long, z0 + i * w];
          slab(px, px + long, pz, pz + w, colour!, 0.86 + luck() * 0.26);
          slab(px + long, px + long + w, pz + w - long, pz + w, colour!, 0.86 + luck() * 0.26);
        }
    } else {
      use("timber");
      const wide = 0.18;
      for (let j = 0; x0 + j * wide < x1; j++)
        for (let z = z0 - luck() * 1.9; z < z1; ) {
          const long = 1.5 + luck() * 0.7;
          slab(x0 + j * wide, x0 + (j + 1) * wide, z, z + long, colour!, 0.86 + luck() * 0.26);
          z += long;
        }
    }
  });
}

function thresholds(b: Bench, plan: HomePlan) {
  b.s.noShadow(() => {
    b.s.use("timber");
    for (const { along, at, thick, holes } of plan.walls)
      for (const { kind, span: [from, to] } of holes) {
        if (kind === "door" || kind === "window") continue;
        if (along === "x") b.s.box((from + to) / 2, -0.008, at, to - from, 0.02, thick + 0.01, 0x8c6a47);
        else b.s.box(at, -0.008, (from + to) / 2, thick + 0.01, 0.02, to - from, 0x8c6a47);
      }
  });
}

/** Middle of each lamp in the ceiling of a room. */
function downlights({ x, z }: Room) {
  const spread = ([a, b]: Span) => {
    const n = Math.max(1, Math.round((b - a) / 2.3));
    return Array.from({ length: n }, (_, i) => a + ((i + 0.5) / n) * (b - a));
  };
  return spread(x).flatMap((u) => spread(z).map((v) => [u, v]));
}

function ceiling(b: Bench, plan: HomePlan) {
  const { half, height: h } = plan,
    // A high ceiling needs stronger lamps.
    high = (h / 2.5) ** 2;
  b.s.use("paint");
  b.s.box(0, h + 0.1, 0, 2 * half.x + 0.6, 0.2, 2 * half.z + 0.6, 0xf3f1eb);
  for (const room of plan.rooms) {
    // A room without a window needs its lamps by day.
    const dim = !stretches(plan).some((s) => s.room === room && s.holes.some((h) => h.kind === "window" || h.kind === "glass"));
    const work = room.id === "office" || room.id === "kitchen" || room.id === "hall" || (room.id === "living" && !plan.rooms.some((r) => r.id === "kitchen"));
    for (const [x, z] of downlights(room)) {
      b.s.noShadow(() => {
        b.turned([[0.052, -0.004], [0.05, -0.008], [0.04, -0.004], [0.04, 0.001]], "paint", 0xf6f4ee, [x, h, z]);
        b.turned([[0.04, -0.0015], [0, -0.0015]].reverse() as [number, number][], "paint", 0xffeed4, [x, h, z], [Math.PI, 0, 0], b.evening || dim ? 1.2 : 0);
      });
      b.shine([x, h - 0.012, z], [0, -1, 0], (dim && !b.evening ? 1.9 : work ? 1.6 : 0.8) * high, dim && !b.evening ? 0xffebd2 : 0xffdcb0, 0.012, dim);
    }
  }
}

function kitchen(b: Bench, { x, z, turn, length, island }: Kitchen, plan: HomePlan, look: HomeLook) {
  const front = cupboards[look.kitchen[0]],
    top = worktops[look.kitchen[1]],
    { box, use } = b.s,
    grain = front.name === "Oak" ? "timber" : "paint",
    slab = top.name === "Oak" ? "timber" : "paint";
  const yaw = yawOf(turn),
    [sin, cos] = [Math.sin(yaw), Math.cos(yaw)],
    // A lamp of the kitchen in the coordinates of the home
    shine = ([u, y, v]: Point, [a, c, d]: Point, power: number, area = 0.02) =>
      b.shine([x + u * cos + v * sin, y, z - u * sin + v * cos], [a * cos + d * sin, c, -a * sin + d * cos], power, 0xffe0b8, area);
  const unit = (u: number, width: number, low: number, high: number, deep: number, v = 0) => {
    use("paint");
    box(u, (low + high) / 2, v + deep / 2 - 0.012, width, high - low, deep - 0.024, b.shade(front.colour!, 0.75));
    b.s.noShadow(() => {
      use(grain);
      box(u, (low + high) / 2, v + deep - 0.01, width - 0.005, high - low - 0.005, 0.02, front.colour!);
    });
  };
  const grip = (u: number, y: number, v: number, long: number, upright = false) =>
    b.s.near(() => {
      use("steel");
      box(u, y, v + 0.012, upright ? 0.011 : long, upright ? long : 0.011, 0.02, look.kitchen[0] === 0 ? 0x3a3d41 : 0xb99a5b);
    });
  b.s.turned(x, z, yaw, () => {
    // From left to right: a tall unit with the ovens, the fridge, then a row with sink and hob
    const left = -length / 2,
      tall = 0.62,
      high = Math.min(2.16, plan.height - 0.25);
    unit(left + tall / 2, tall, 0.1, high, counter);
    unit(left + tall * 1.5, tall, 0.1, high, counter);
    grip(left + tall * 1.92, 1.15, counter, 0.5, true);
    use("paint");
    b.s.noShadow(() => {
      box(left + tall / 2, 1.2, counter + 0.004, 0.56, 0.52, 0.012, 0x121417);
      box(left + tall / 2, 1.56, counter + 0.004, 0.56, 0.17, 0.012, 0x1a1d21);
    });
    grip(left + tall / 2, 1.41, counter + 0.012, 0.44);
    const from = left + 2 * tall,
      run = length / 2 - from,
      n = Math.max(2, Math.round(run / 0.6)),
      wide = run / n;
    for (let i = 0; i < n; i++) {
      const u = from + (i + 0.5) * wide;
      if (i % 2) {
        unit(u, wide, 0.1, 0.86, counter - 0.03);
        grip(u, 0.78, counter - 0.03, 0.18);
      } else
        for (const [low, up] of [[0.1, 0.36], [0.362, 0.62], [0.622, 0.86]]) {
          unit(u, wide, low, up, counter - 0.03);
          grip(u, up - 0.05, counter - 0.03, 0.18);
        }
    }
    use("paint");
    box(0, 0.05, 0.27, length, 0.1, 0.5, dark);
    use(slab);
    box(from + run / 2, 0.88, counter / 2, run, 0.04, counter, top.colour!);
    b.s.noShadow(() => {
      use("tile");
      box(from + run / 2, 1.17, 0.012, run, 0.55, 0.012, mix(top.colour!, white, 0.6));
      // Sink with its tap, and the hob
      const sink = from + wide * 0.62,
        hob = from + run - wide * 0.7;
      use("steel");
      box(sink, 0.9015, 0.31, 0.5, 0.004, 0.4, 0x8f9598);
      use("paint");
      box(sink, 0.9025, 0.31, 0.44, 0.004, 0.34, 0x5b6164);
      box(hob, 0.9025, 0.31, 0.58, 0.006, 0.5, 0x0e1012);
      b.bent([[sink, 0.9, 0.08], [sink, 1.16, 0.08], [sink, 1.26, 0.16], [sink, 1.16, 0.24]], 0.012, "steel", 0xb5babc, 20);
      b.s.near(() => {
        for (const e of [-1, 1]) for (const k of [-1, 1]) b.turned([[0.075, 0], [0.08, 0.001], [0.07, 0.001]], "paint", 0x4a4e52, [hob + e * 0.14, 0.906, 0.31 + k * 0.12]);
      });
      b.turned([[0, 0], [0.09, 0], [0.095, 0.1], [0.088, 0.1], [0.085, 0.01], [0, 0.01]], "steel", 0xb5babc, [hob - 0.14, 0.907, 0.2]);
      // Boards, jars and a plant
      use("timber");
      box(from + run * 0.5, 1.06, 0.045, 0.24, 0.32, 0.018, 0xa97c4c, 0, 0, -0.13);
      for (const [i, c] of [0xc7795a, 0xe9e4d8, 0x54666b].entries()) b.turned([[0, 0], [0.04, 0], [0.045, 0.1 + i * 0.02], [0.03, 0.12 + i * 0.02], [0, 0.125 + i * 0.02]], "paint", c, [from + 0.16 + i * 0.1, 0.9, 0.12]);
    });
    // Cupboards on the wall, where no window is
    const [low, up] = [1.48, high],
      windows = plan.walls.flatMap((w) => (w.outer && (w.along === "x") === (turn % 4 === 0) && Math.abs((w.along === "x" ? z : x) - w.at) < 0.2 ? w.holes.filter((h) => h.kind !== "door") : []));
    for (let i = 0; i < n; i++) {
      const u = from + (i + 0.5) * wide,
        at = turn % 4 === 0 ? x + u * cos : z - u * sin;
      if (windows.some((h) => at + wide / 2 > h.span[0] - 0.06 && at - wide / 2 < h.span[1] + 0.06)) continue;
      unit(u, wide, low, up, 0.35);
      grip(u + (i % 2 ? -1 : 1) * (wide / 2 - 0.05), low + 0.14, 0.35, 0.16, true);
      b.s.noShadow(() => b.s.lamp(b.evening ? 1 : 0, u, low - 0.006, 0.2, wide - 0.1, 0.01, 0.02, 0xffe6c4));
      shine([u, low - 0.014, 0.2], [0, -1, 0.25], 0.5);
    }
  });
  if (!island) return;
  b.s.turned(island.x, island.z, yaw, () => {
    const { length: l, depth: d } = island,
      body = d - 0.3,
      n = Math.round(l / 0.6),
      wide = (l - 0.06) / n;
    // Drawers face the row, and stools stand on the other side.
    use("paint");
    box(0, 0.05, -0.1, l - 0.1, 0.1, body - 0.1, dark);
    use(grain);
    box(0, 0.48, -0.14, l - 0.06, 0.76, body, front.colour!);
    b.s.noShadow(() => {
      for (let i = 0; i < n; i++) for (const [low, h] of [[0.1, 0.37], [0.475, 0.38]]) box(-l / 2 + 0.03 + (i + 0.5) * wide, low + h / 2, -0.14 - body / 2 - 0.008, wide - 0.006, h - 0.004, 0.018, front.colour!);
    });
    use(slab);
    b.soft([l, 0.045, d], slab, top.colour!, [0, 0.8825, 0], undefined, 0.008);
    const stools = Math.max(2, Math.floor(l / 0.75));
    for (let i = 0; i < stools; i++) {
      const u = ((i + 0.5) / stools - 0.5) * (l - 0.2),
        v = d / 2 - 0.02;
      for (const e of [-1, 1]) for (const k of [-1, 1]) b.s.pipe([u + e * 0.19, 0, v + k * 0.17], [u + e * 0.13, 0.62, v + k * 0.12], 0.011, dark);
      for (const k of [-1, 1]) b.s.pipe([u - 0.17, 0.22, v + k * 0.15], [u + 0.17, 0.22, v + k * 0.15], 0.008, dark);
      b.turned([[0, 0], [0.17, 0], [0.185, 0.02], [0.18, 0.05], [0, 0.06]], "paint", 0x9a6238, [u, 0.62, v]);
    }
    b.turned([[0, 0], [0.07, 0], [0.17, 0.07], [0.162, 0.072], [0.06, 0.012], [0, 0.012]], "paint", 0xe9e4d8, [l * 0.22, 0.905, 0]);
    for (const [u, v, c] of [[-0.05, 0.02, 0xc0392b], [0.05, 0.04, 0x9bb03a], [0.01, -0.05, 0xd98a2b]] as const) b.add(new T.SphereGeometry(0.042, 14, 10), "paint", c, [l * 0.22 + u, 0.955, v]);
  });
}

// ------------------------------------------------------------ light

/** Which way the sun shines by day: in from the back, over the right shoulder of somebody who looks out there. */
export const sunRay = new T.Vector3(-0.5, -0.52, 0.69).normalize();
const sky = { day: { tone: 0xdbe8ff, power: 3.8 }, evening: { tone: 0x4a68b8, power: 0.42 } };

/**
 * Light through the windows, and the faces that throw it back. `room` keeps it behind the right walls.
 * A face stands a little in front of its wall. Right on it, it would leave a spot there.
 */
export function daylight(plan: HomePlan, look: HomeLook, evening: boolean) {
  const lamps: Glow[] = [],
    faces: Glow[] = [],
    { tone, power: full } = evening ? sky.evening : sky.day,
    // The eye gets used to the light, so a home with much glass does not look brighter by as much as it is.
    glazed = plan.walls.flatMap((w) => w.holes).reduce((n, h) => n + (h.kind === "window" || h.kind === "glass" ? (h.span[1] - h.span[0]) * (h.high - h.low) : 0), 0) / (4 * plan.half.x * plan.half.z),
    power = full * Math.min(1, 0.15 / glazed) ** 0.75,
    of = (room: Room) => look.rooms.find((r) => r.room === room.id)!;
  const face = (at: Point, way: Point, area: number, colour: T.ColorRepresentation, room: string) =>
    faces.push({ at: new T.Vector3(...at), way: new T.Vector3(...way), area, tone: new T.Color(colour), room });
  const steps = ([from, to]: Span, most: number) => {
    const n = Math.max(1, Math.round((to - from) / most));
    return Array.from({ length: n }, (_, i) => ({ at: from + ((i + 0.5) / n) * (to - from), size: (to - from) / n }));
  };
  for (const room of plan.rooms) {
    const ground = floors[of(room).floor].colour!;
    for (const u of steps(room.x, 1.9)) for (const v of steps(room.z, 1.9)) face([u.at, 0.14, v.at], [0, 1, 0], u.size * v.size, ground, room.id);
    for (const u of steps(room.x, 3)) for (const v of steps(room.z, 3)) face([u.at, plan.height - 0.14, v.at], [0, -1, 0], u.size * v.size, 0xe8e6e0, room.id);
  }
  for (const s of stretches(plan)) {
    const run = s.wall.along === "x",
      inward = s.side === "n" || s.side === "w" ? 1 : -1,
      put = (at: number, y: number, off: number): Point => (run ? [at, y, s.face + inward * off] : [s.face + inward * off, y, at]),
      way: Point = run ? [0, 0, inward] : [inward, 0, 0],
      own = of(s.room),
      wall = own.feature > 1 && s.side === s.room.feature && features[own.feature].colour ? features[own.feature].colour! : paints[own.paint].colour!;
    for (const { at, size } of steps(s.span, 2.8)) {
      const open = s.holes.reduce((n, h) => n + Math.max(0, Math.min(h.span[1], at + size / 2) - Math.max(h.span[0], at - size / 2)) * (h.kind === "door" ? 0 : h.high - h.low), 0),
        area = size * plan.height - open;
      if (area > 0.5) face(put(at, plan.height / 2, 0.22), way, area, wall, s.room.id);
    }
    for (const h of s.holes) {
      if (h.kind !== "window" && h.kind !== "glass") continue;
      for (const u of steps(h.span, 1.1))
        for (const v of steps([Math.max(h.low, 0.1), h.high], 1.2))
          lamps.push({ at: new T.Vector3(...put(u.at, v.at, -0.02)), way: new T.Vector3(...way), area: u.size * v.size * 0.86, tone: new T.Color(tone).multiplyScalar(power), room: s.room.id });
      const enters = sunRay.dot(new T.Vector3(...way));
      if (evening || enters <= 0) continue;
      // Where the sun lands, the floor shines back.
      for (const u of steps(h.span, 1.6)) {
        const from = new T.Vector3(...put(u.at, (h.low + h.high) / 2, 0)),
          to = from.addScaledVector(sunRay, (from.y - 0.04) / -sunRay.y),
          room = roomAt(plan, to.x, to.z);
        if (!room) continue;
        lamps.push({
          at: to,
          way: new T.Vector3(0, 1, 0),
          area: (u.size * (h.high - h.low) * enters) / -sunRay.y,
          tone: new T.Color(floors[of(room).floor].colour!).multiply(new T.Color(0xfff0d8)).multiplyScalar(1.9),
          room: room.id,
        });
      }
    }
  }
  return { lamps, faces };
}
