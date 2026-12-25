import * as T from "three";
import { Structure, asphalt, pale, steel, trim, warm, type Point } from "./architecture";
import type { Palette } from "./materials";
import type { Plan, Plot } from "./plan";
import { utility } from "./layout";
import { free, pathsOf, roadsOf } from "./streets";

export const gold = 0xe3a321;
const tube = 0x9aa2a6;

/** Scaffold along x: standards, ledgers, boards with their guard rails, bracing and a net. The front looks to +z. */
export function scaffold(s: Structure, x: number, y: number, z: number, length: number, height: number) {
  const { box: b, use, pipe } = s,
    bays = Math.max(1, Math.round(length / 2.4)),
    lifts = Math.max(1, Math.round(height / 2)),
    deep = 1.3,
    at = (i: number) => x + (i / bays - 0.5) * length,
    lift = height / lifts;
  use("steel");
  for (let i = 0; i <= bays; i++)
    for (const o of [0, -deep]) {
      pipe([at(i), y, z + o], [at(i), y + height + 1.05, z + o], 0.025, tube);
      s.near(() => b(at(i), y + 0.02, z + o, 0.18, 0.04, 0.18, 0x7c8387));
    }
  for (let k = 0; k <= lifts; k++) {
    const h = y + 0.25 + k * lift;
    use("steel");
    for (const o of [0, -deep]) pipe([at(0) - 0.15, h, z + o], [at(bays) + 0.15, h, z + o], 0.025, tube);
    for (let i = 0; i <= bays; i++) pipe([at(i), h - 0.05, z + 0.15], [at(i), h - 0.05, z - deep - 0.15], 0.025, tube);
    if (!k) continue;
    use("timber");
    for (let j = 0; j < 5; j++) b(x, h + 0.04, z - 0.14 - j * 0.255, length + 0.2, 0.038, 0.225, 0xb08c5c + (j % 2) * 0x0a0806);
    b(x, h + 0.16, z - 0.02, length + 0.1, 0.2, 0.03, 0xb99560);
    use("steel");
    for (const up of [0.55, 1]) pipe([at(0), h + up, z], [at(bays), h + up, z], 0.022, tube);
    for (const e of [0, bays]) for (const up of [0.55, 1]) pipe([at(e), h + up, z], [at(e), h + up, z - deep], 0.022, tube);
  }
  for (let i = 0; i < bays; i += 3)
    for (let k = 0; k < lifts; k++) {
      const [from, to] = k % 2 ? [at(i + 1), at(i)] : [at(i), at(Math.min(bays, i + 1))];
      pipe([from, y + 0.25 + k * lift, z + 0.05], [to, y + 0.25 + (k + 1) * lift, z + 0.05], 0.022, tube);
    }
  // A ladder in the first bay.
  use("steel");
  for (const e of [-0.2, 0.2]) pipe([at(0) + 0.7 + e, y, z - 0.5], [at(0) + 0.7 + e, y + lift + 1.1, z - 0.9], 0.02, 0xc0c6c8);
  s.near(() => {
    for (let i = 1; i < (lift + 1) / 0.27; i++) {
      const k = (i * 0.27) / (lift + 1.1);
      pipe([at(0) + 0.5, y + i * 0.27, z - 0.5 - k * 0.4], [at(0) + 0.9, y + i * 0.27, z - 0.5 - k * 0.4], 0.012, 0xc0c6c8);
    }
    // Couplers where two tubes meet.
    for (let i = 0; i <= bays; i++) for (let k = 0; k <= lifts; k++) b(at(i), y + 0.25 + k * lift, z + 0.03, 0.09, 0.09, 0.09, 0x6f767a);
  });
  // Debris netting on some lifts. It hangs in soft waves between the standards.
  if (lifts < 2) return;
  const cloth = new T.PlaneGeometry(length, lift * Math.ceil(lifts / 2), bays * 6, 6),
    { position, uv } = cloth.attributes;
  for (let i = 0; i < position.count; i++) {
    const u = position.getX(i) / length + 0.5,
      v = position.getY(i);
    position.setXYZ(
      i,
      x + (u - 0.5) * length,
      y + 0.3 + height - (lift * Math.ceil(lifts / 2)) / 2 + v,
      z + 0.08 + Math.abs(Math.sin(u * bays * Math.PI)) * 0.11 + Math.sin(v * 1.9 + u * 21) * 0.025,
    );
    uv.setXY(i, u * length, v);
  }
  cloth.computeVertexNormals();
  const back = cloth.clone();
  back.setIndex(Array.from(cloth.index!.array).reverse());
  back.computeVertexNormals();
  s.shape(cloth, "fabric", 0x4f7f62, 0);
  s.shape(back, "fabric", 0x4f7f62, 0);
}

/** Steel fence panels on rubber feet, as they stand around every site. */
function siteFence(s: Structure, x: number, y: number, z: number, count: number, turned = false) {
  const { box: b, use, pipe } = s,
    wide = 2.2;
  for (let i = 0; i < count; i++) {
    const from = (i - count / 2) * wide + 0.04,
      to = from + wide - 0.08,
      at = (u: number, h: number): Point => (turned ? [x, y + h, z + u] : [x + u, y + h, z]);
    use("steel");
    for (const u of [from, to]) pipe(at(u, 0.05), at(u, 2), 0.02, 0xb3babd);
    for (const h of [0.15, 1.98]) pipe(at(from, h), at(to, h), 0.018, 0xb3babd);
    use("rubber");
    b(...at(from - 0.04, 0.07), turned ? 0.62 : 0.22, 0.14, turned ? 0.22 : 0.62, 0x3a3c3e);
    s.near(() => {
      use("steel");
      for (let u = from + 0.1; u < to; u += 0.11) b(...at(u, 1.06), 0.005, 1.82, 0.005, 0xa9b0b3);
      for (let h = 0.4; h < 1.9; h += 0.3)
        b(...at((from + to) / 2, h), turned ? 0.006 : to - from, 0.006, turned ? to - from : 0.006, 0xa9b0b3);
    });
  }
}

/** Site office: a steel box with a window, a door and a step. The front looks to +z. */
function cabin(s: Structure, x: number, y: number, z: number, colour: number) {
  const { box: b, use, pipe } = s;
  use("cladding");
  b(x, y + 1.42, z, 4.8, 2.4, 2.3, colour);
  use("steel");
  b(x, y + 2.66, z, 4.9, 0.1, 2.4, 0xb6bcbf);
  b(x, y + 0.2, z, 4.9, 0.14, 2.4, 0x5d656a);
  for (const e of [-1, 1])
    for (const k of [-1, 1]) {
      b(x + e * 2.4, y + 1.42, z + k * 1.15, 0.12, 2.5, 0.12, 0xb6bcbf);
      b(x + e * 2.1, y + 0.07, z + k * 0.9, 0.35, 0.14, 0.35, 0x8a8a84);
    }
  use("glass");
  b(x - 0.9, y + 1.6, z + 1.16, 1.5, 0.95, 0.04, 0x33505c);
  use("paint");
  b(x + 1.3, y + 1.32, z + 1.17, 0.86, 2, 0.05, 0xdfe2e0);
  for (const h of [1.1, 2.1]) b(x - 0.9, y + h, z + 1.18, 1.6, 0.06, 0.05, 0xf0f0ec);
  for (const u of [-1.68, -0.9, -0.12]) b(x + u, y + 1.6, z + 1.18, 0.06, 1, 0.05, 0xf0f0ec);
  use("steel");
  b(x + 1.3, y + 0.16, z + 1.55, 1.1, 0.05, 0.7, 0x8d959a);
  s.near(() => {
    pipe([x + 0.95, y + 1.2, z + 1.24], [x + 1.08, y + 1.2, z + 1.24], 0.012, 0x3b4044);
    for (const u of [0.78, 1.82]) for (const o of [1.25, 1.85]) pipe([x + u, y, z + o], [x + u, y + 1.1, z + o], 0.018, gold);
    for (const u of [0.78, 1.82]) pipe([x + u, y + 1.1, z + 1.25], [x + u, y + 1.1, z + 1.85], 0.018, gold);
    use("paint");
    b(x + 0.4, y + 1.75, z + 1.17, 0.42, 0.3, 0.02, 0xe8c832);
  });
}

/** Materials wait in the yard: bricks on pallets, planks, pipes, sand and a skip. */
function yard(s: Structure, x: number, y: number, z: number) {
  const { box: b, use, pipe } = s;
  for (const [i, colour] of [0xa2604a, 0x9d5c46, 0xb8b4a8].entries()) {
    const u = x + i * 1.6;
    use("timber");
    for (const e of [-0.42, 0, 0.42]) b(u, y + 0.05, z + e, 1.15, 0.1, 0.1, 0xa88a62);
    b(u, y + 0.12, z, 1.2, 0.03, 1, 0xb4966c);
    use("brick");
    b(u, y + 0.58, z, 1.05, 0.88, 0.92, colour);
    s.near(() => {
      use("rubber");
      for (const e of [-0.3, 0.3]) b(u + e, y + 0.58, z, 0.02, 0.895, 0.935, 0x202224);
    });
  }
  use("timber");
  for (let k = 0; k < 4; k++)
    for (let i = 0; i < 6; i++) b(x + 6.6, y + 0.12 + k * 0.07, z - 0.55 + i * 0.22, 3.6, 0.05, 0.2, 0xb69262 + ((i + k) % 3) * 0x060504);
  use("steel");
  for (const [i, h] of [
    [0, 0.11],
    [1, 0.11],
    [2, 0.11],
    [0.5, 0.29],
    [1.5, 0.29],
  ])
    pipe([x + 9.3, y + h, z - 0.4 + i * 0.22], [x + 13, y + h, z - 0.4 + i * 0.22], 0.1, 0x6f4a35);
  const heap = new T.SphereGeometry(1.25, 14, 5, 0, Math.PI * 2, 0, Math.PI / 2).scale(1.25, 0.72, 1);
  (heap.attributes.uv as T.BufferAttribute).applyMatrix3(new T.Matrix3().makeScale(7, 2));
  s.shape(heap.translate(x - 2.6, y, z), "soil", 0xc0a676, 0);
}

/** The board with the kind of work and how far it is, on its own two posts. */
function siteBoard(s: Structure, x: number, y: number, z: number, text: string) {
  const { box: b, use } = s;
  use("steel");
  for (const e of [-1, 1]) {
    s.pipe([x + e * 2.6, y, z - 0.1], [x + e * 2.6, y + 3, z - 0.1], 0.05, 0x7d8589);
    s.pipe([x + e * 2.6, y, z - 1.1], [x + e * 2.6, y + 1.9, z - 0.13], 0.035, 0x7d8589);
  }
  use("paint");
  b(x, y + 2.2, z - 0.03, 7.1, 1.3, 0.05, 0xe9e9e4);
  s.sign(text, x, y + 2.3, z + 0.005, 7, 0.9, "#22354a");
  for (let i = 0; i < 14; i++) b(x + (i - 6.5) * 0.5, y + 1.68, z, 0.3, 0.14, 0.012, i % 2 ? gold : 0x24282b);
}

/** A beacon on a post: amber while work goes on, green when it is nearly done. */
function warning(s: Structure, x: number, y: number, z: number, colour: number) {
  s.use("steel");
  s.pipe([x, y, z], [x, y + 2.3, z], 0.03, 0x7d8589);
  s.shape(new T.SphereGeometry(0.11, 10, 7).translate(x, y + 2.4, z), "paint", colour, -0.8);
  s.use("rubber");
  s.pipe([x, y, z], [x, y + 0.1, z], 0.22, 0x303335);
}

/** Tower crane: a lattice mast, the jib with its ties, cab and ballast. */
function crane(s: Structure, x: number, z: number, mast: number) {
  const { box: b, use, pipe } = s,
    w = 0.65;
  use("concrete");
  b(x, 0.4, z, 3.4, 0.8, 3.4, 0x9c9a92);
  use("paint");
  const step = 1.6;
  for (const e of [-1, 1]) for (const k of [-1, 1]) pipe([x + e * w, 0.6, z + k * w], [x + e * w, mast, z + k * w], 0.07, gold);
  for (let h = 0.8, i = 0; h < mast - step; h += step, i++) {
    const d = i % 2 ? 1 : -1;
    for (const k of [-1, 1]) {
      pipe([x - d * w, h, z + k * w], [x + d * w, h + step, z + k * w], 0.035, gold);
      pipe([x + k * w, h, z + d * w], [x + k * w, h + step, z - d * w], 0.035, gold);
      pipe([x - w, h, z + k * w], [x + w, h, z + k * w], 0.035, gold);
      pipe([x + k * w, h, z - w], [x + k * w, h, z + w], 0.035, gold);
    }
  }
  use("steel");
  pipe([x, mast, z], [x, mast + 0.35, z], 0.85, 0x5a6266);
  // The jib is a triangle in section, and hangs on two ties from the peak.
  const y = mast + 0.6,
    reach = 17,
    tail = -5.4,
    peak: Point = [x, mast + 3.4, z];
  use("paint");
  for (const k of [-1, 1]) pipe([x + tail, y, z + k * 0.45], [x + reach, y, z + k * 0.45], 0.05, gold);
  pipe([x + 0.8, y + 0.9, z], [x + reach, y + 0.75, z], 0.05, gold);
  for (let u = 0.8; u < reach - 1; u += 1.2)
    for (const k of [-1, 1]) {
      pipe([x + u, y, z + k * 0.45], [x + u + 0.6, y + 0.88, z], 0.025, gold);
      pipe([x + u + 0.6, y + 0.88, z], [x + u + 1.2, y, z + k * 0.45], 0.025, gold);
    }
  for (const e of [-0.45, 0.45]) for (const k of [-0.45, 0.45]) pipe([x + e, y, z + k], peak, 0.045, gold);
  use("steel");
  for (const u of [tail + 0.6, reach * 0.45, reach * 0.86]) pipe(peak, [x + u, y + (u > 0 ? 0.85 : 0.1), z], 0.02, 0x3c4144);
  use("concrete");
  for (let i = 0; i < 3; i++) b(x + tail + 0.4 + i * 0.52, y - 0.55, z, 0.46, 1.5, 1.2, 0x8d8b84);
  use("paint");
  b(x + 1.15, mast - 0.55, z + 0.9, 1.2, 1.5, 1.15, pale);
  use("glass");
  b(x + 1.5, mast - 0.4, z + 0.92, 0.62, 1, 1.2, 0x2b4350);
  use("steel");
  const hook = mast * 0.62;
  b(x + reach * 0.72, y - 0.12, z, 1, 0.2, 0.95, 0x4b5256);
  for (const e of [-0.14, 0.14]) pipe([x + reach * 0.72 + e, y, z], [x + reach * 0.72 + e, hook, z], 0.012, 0x24282a);
  b(x + reach * 0.72, hook - 0.2, z, 0.34, 0.46, 0.2, gold);
  pipe([x + reach * 0.72, hook - 0.4, z], [x + reach * 0.72, hook - 0.75, z], 0.035, 0x2f3437);
}

export function workSite(s: Structure, p: Plot) {
  const { box: b, use, pipe } = s,
    job = p.works;
  if (!job) return;
  s.wear = 0;
  const { kind, level, building } = p.row,
    y = kind === "pitch" ? 0.25 : kind === "stadium" ? 0.145 : kind === "training_ground" ? 0.2 : 0.02,
    z = p.depth / 2 - 0.4,
    stand = kind === "stadium",
    flat = kind === "pitch" || kind === "training_ground" || kind === "training_equipment" || kind === "team_bus";
  // Work on the stadium has its compound at the corner of the plaza.
  const text = job.label + " · " + Math.floor(job.progress * 100) + "%";
  const yardX = stand ? -p.width * 0.36 : 0,
    front = stand ? p.depth / 2 - 3.2 : z;
  siteBoard(s, yardX, y, front, text);
  const amber = job.progress < 0.75 ? 0xff8c0e : 0xb8e965;
  for (const x of [-10, 10]) warning(s, yardX + x, y, front, amber);
  siteFence(s, yardX - 6.9, y, front - 0.25, 3);
  siteFence(s, yardX + 6.9, y, front - 0.25, 3);
  const depth = stand ? 5 : Math.min(3, Math.floor((p.depth * 0.2) / 2.2));
  if (depth) for (const e of [-1, 1]) siteFence(s, yardX + e * 10.2, y, front - 0.3 - (depth * 2.2) / 2, depth, true);
  if (stand) {
    cabin(s, yardX + 6.6, y, front - 4.4, 0x9fb0b8);
    cabin(s, yardX + 6.6, y + 2.72, front - 4.4, 0xb9b49f);
  } else if (!flat && !level) cabin(s, p.width * 0.36, y, z - 4.6, 0x9fb0b8);

  // A first installation rises in place. Repairs and expansions retain
  // the occupied asset until the career changes its level.
  const rising = !level && building && p.row.work?.action === "upgrade",
    w = p.width * 0.52,
    d = p.depth * 0.5;
  if (rising) {
    use("soil");
    b(0, 0.05, 0, w + 5, 0.1, d + 5, 0x7a6243);
    use("concrete");
    b(0, 0.19, 0, w, 0.19, d, 0xb4aaa0);
    const top = job.progress * 5,
      walls = job.progress > 0.52 ? Math.min(1, (job.progress - 0.4) * 2.4) * top : 0;
    for (const e of [-1, 1]) {
      use("steel");
      for (let i = -2; i <= 2; i++) {
        // An H section: two flanges and a web.
        for (const k of [-1, 1]) b((w * i) / 4, top * 0.5 + 0.3, (e * d) / 2 + k * 0.095, 0.2, top, 0.018, 0x8a4a35);
        b((w * i) / 4, top * 0.5 + 0.3, (e * d) / 2, 0.014, top, 0.18, 0x8a4a35);
      }
      if (top > 1) {
        for (const k of [-1, 1]) b(0, top + 0.3 + k * 0.095, (e * d) / 2, w, 0.018, 0.18, 0x8a4a35);
        b(0, top + 0.3, (e * d) / 2, w, 0.18, 0.014, 0x8a4a35);
        b((e * w) / 2, top + 0.3, 0, 0.16, 0.24, d, 0x8a4a35);
      }
      use("brick");
      if (walls) {
        b((e * w) / 2 + e * 0.2, walls / 2 + 0.25, 0, 0.22, walls, d + 0.4, 0xaa7965);
        // The front is still open where windows and the door will be.
        const n = 6;
        for (let i = 0; i <= n; i++) b((i / n - 0.5) * w, walls / 2 + 0.25, e * (d / 2 + 0.2), i % 2 ? 1.1 : 0.7, walls, 0.22, 0xaa7965);
        b(0, 0.6, e * (d / 2 + 0.2), w, 0.7, 0.22, 0xaa7965);
      }
    }
    if (job.progress > 0.35 && top > 1) {
      use("timber");
      for (let i = 0; i <= 12; i++) b((i / 12 - 0.5) * w, top + 0.5, 0, 0.07, 0.22, d, 0xb99663);
    }
    use("cladding");
    if (job.progress > 0.75) b(0, top + 0.68, 0, w + 1, 0.16, d + 1, trim);
  }
  if (job.progress < 0.25) {
    if (stand) yard(s, yardX - 6, y, front - 3);
    else yard(s, -4, y, z - 2.2);
  } else if (job.progress < 0.75) {
    const machine = building && job.label !== "repair";
    if (stand) {
      yard(s, yardX - 6, y, front - 3);
      crane(s, -p.width * 0.4, p.depth * 0.33, 30);
    } else {
      if (machine) crane(s, -p.width * 0.4, p.depth * 0.33 - 3, 15);
      if (flat) yard(s, -4, y, z - 2.2);
      else if (rising) {
        scaffold(s, 0, 0.1, d / 2 + 1.9, w * 0.96, 4);
        yard(s, -p.width * 0.1, y, z - 2.4);
      } else {
        const away = (p.depth * (0.46 + 0.057 * level)) / 2;
        scaffold(s, p.width * 0.12, 0.16, away + 1.35, 12, 4);
      }
    }
  } else if (!stand) {
    use("steel");
    for (const e of [-1, 1]) pipe([e * 4, y, z - 1.4], [e * 4, y + 1, z - 1.4], 0.02, tube);
    yard(s, 2, y, z - 2);
  }
}

// Small improvements share one batch per site, including the engraved
// utility routes. They have no implicit effect on match or training odds.
export function infrastructure(scene: T.Object3D, plan: Plan, palette: Palette) {
  const s = new Structure(palette),
    { box: b, use } = s;
  use("concrete");
  // Edging stones around the land, just proud of the paving. Roads, pavements and the paths to the buildings cut through.
  const paths = pathsOf(plan).map(({ x, z, depth }) => ({
      axis: "z" as const,
      at: x,
      from: z - depth / 2,
      to: z + depth / 2,
      half: 0,
      walk: 0,
    })),
    roads = [...roadsOf(plan), ...paths];
  const edge = (axis: "x" | "z", at: number, middle: number, length: number) => {
    const line = { axis, at, from: middle - length / 2, to: middle + length / 2, half: 0, walk: 0 };
    for (const [from, to] of free(line, roads, 0, 2))
      if (axis === "x") b((from + to) / 2, 0.06, at, to - from, 0.2, 0.18, trim);
      else b(at, 0.06, (from + to) / 2, 0.18, 0.2, to - from, trim);
  };
  for (const a of plan.parcels)
    for (const d of [-1, 1]) {
      edge("z", a.x + (d * a.width) / 2, a.z, a.depth);
      edge("x", a.z + (d * a.depth) / 2, a.x, a.width);
    }
  for (const { rect, item, work } of plan.improvements) {
    const { x, z, width, depth } = rect;
    const f = item.feature,
      vertical = item.pose.turn === 1;
    const len = item.length;
    const part = (along: number, y: number, across: number, l: number, h: number, w: number, c: number) =>
      b(x + (vertical ? across : along), y, z + (vertical ? along : across), vertical ? w : l, h, vertical ? l : w, c);
    const line = (along: number, y: number, l: number, w: number) => {
      const at = along - len / 2;
      s.mark(x + (vertical ? 0 : at), y, z + (vertical ? at : 0), vertical ? w : l, vertical ? l : w, pale, 0.35);
    };
    if (f === "road" || f === "path" || f === "parking") {
      const across = vertical ? width : depth,
        top = f === "road" ? 0.18 : 0.155;
      use(f === "path" ? "paving" : "asphalt");
      b(x, top - 0.065, z, width, 0.13, depth, f === "path" ? 0xc9bda4 : asphalt);
      // Kerbs along both sides, flush with a path.
      use("concrete");
      for (const e of [-1, 1])
        part(0, top - (f === "path" ? 0.06 : 0.02), e * (across / 2 - 0.06), len, f === "path" ? 0.13 : 0.2, 0.13, 0xa9a9a3);
      if (f === "road") for (let d = 2; d < len - 1; d += 5) line(d, top + 0.004, 2, 0.12);
      if (f === "parking")
        for (let d = 0; d <= len; d += 2.5) {
          line(d, top + 0.004, 0.1, 10.6);
          for (const e of [-1, 1]) {
            const [u, v] = [d + 1.25 - len / 2, e * 2.7],
              oil = 0.2 + ((d * 2 + e + 5) % 9) * 0.08;
            if (d + 2.5 <= len)
              s.patch(x + (vertical ? v : u), top + 0.002, z + (vertical ? u : v), vertical ? 5 : 2.38, vertical ? 2.38 : 5, asphalt, oil);
          }
        }
    } else if (utility(f)) {
      use("paint");
      part(0, f === "power" ? 0.235 : 0.208, 0, len, 0.02, 0.33, f === "power" ? 0xffb432 : 0x41b3c5);
      for (let d = 1; d < len; d += 10) part(d - len / 2, 0.23, 0, 0.86, 0.08, 0.86, steel);
    } else if (f === "hedge") {
      s.hedge({ x, y: 0.71, z, width, height: 1.55, depth, colour: 0x365425 });
    } else if (f === "lights") {
      use("steel");
      for (let d = 2.5; d < len; d += 10) {
        const [px, pz] = vertical ? [x, z + d - len / 2] : [x + d - len / 2, z];
        // One post with a head to both sides.
        const at = (u: number, y: number): Point => (vertical ? [px + u, y, pz] : [px, y, pz + u]);
        s.pipe([px, 0, pz], [px, 1, pz], 0.08, 0x59646b);
        s.pipe([px, 1, pz], [px, 6, pz], 0.055, 0x59646b);
        s.pipe(at(-0.85, 6), at(0.85, 6), 0.035, 0x59646b);
        for (const e of [-0.85, 0.85]) {
          b(...at(e, 6.05), vertical ? 0.62 : 0.28, 0.08, vertical ? 0.28 : 0.62, 0x4b555b);
          s.lamp(1, ...at(e, 6), vertical ? 0.54 : 0.2, 0.03, vertical ? 0.2 : 0.54, warm);
        }
        s.pool({ x: px, z: pz, height: 6, reach: 16, colour: warm, power: 0.9 });
      }
    }
    // Barriers with a striped board stand where the work still has to come.
    if (work !== undefined)
      for (let d = work * len; d < len; d += 4) {
        const u = d - len / 2;
        use("paint");
        for (const y of [0.45, 1.05]) part(u, y, 0, 1.9, 0.07, 0.06, 0xe8761f);
        for (const e of [-0.92, 0, 0.92]) part(u + e, 0.72, 0, 0.06, 0.74, 0.06, 0xe8761f);
        for (let i = 0; i < 8; i++) part(u + (i - 3.5) * 0.235, 0.88, 0.035, 0.235, 0.19, 0.02, i % 2 ? 0xb5201f : 0xf0efe9);
        use("rubber");
        for (const e of [-0.92, 0.92]) part(u + e, 0.27, 0, 0.09, 0.06, 0.62, 0x2c2e30);
      }
  }
  s.finish(scene);
}
