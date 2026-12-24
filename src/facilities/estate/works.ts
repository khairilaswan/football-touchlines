import * as T from "three";
import { Structure, asphalt, pale, steel, trim, warm } from "./architecture";
import type { Palette } from "./materials";
import type { Plan, Plot } from "./plan";
import { utility } from "./layout";

export function workSite(s: Structure, p: Plot) {
  const { box: b, use } = s,
    job = p.works;
  if (!job) return;
  s.wear = 0;
  const z = p.depth / 2 - 0.4;
  const y = p.row.kind === "pitch" ? 0.25 : 0;
  use("paint");
  for (let i = -4; i <= 4; i++) b(i * 2, 1.05 + y, z, 1.97, 2, 0.13, i % 2 ? 0xefb940 : steel);
  s.sign(job.label + " · " + Math.floor(job.progress * 100) + "%", 0, 1.4 + y, z + 0.12, 7, 1, "#22354a");
  for (const x of [-10, 10]) {
    b(x, 1.85, z, 0.14, 3.7, 0.14, steel);
    b(x, 3.75, z, 0.4, 0.45, 0.4, 0xff8c0e);
  }
  // A first installation rises in place. Repairs and expansions retain
  // the occupied asset until the career changes its level.
  if (!p.row.level && p.row.building && p.row.work?.action === "upgrade") {
    const w = p.width * 0.52,
      d = p.depth * 0.5;
    use("concrete");
    b(0, 0.19, 0, w, 0.19, d, 0xb4aaa0);
    const top = job.progress * 5;
    for (const e of [-1, 1]) {
      use("steel");
      for (let i = -2; i <= 2; i++) b((w * i) / 4, top * 0.5 + 0.3, (e * d) / 2, 0.21, top, 0.21, steel);
      if (top > 1) b(0, top + 0.3, (e * d) / 2, w, 0.19, 0.21, steel);
      use("brick");
      if (job.progress > 0.52) b((e * w) / 2, top * 0.5, 0, 0.2, top, d, 0xaa7965);
    }
    use("cladding");
    if (job.progress > 0.75) b(0, top + 0.53, 0, w + 1, 0.28, d + 1, trim);
  }
  if (job.progress < 0.25) {
    use("timber");
    for (let i = 0; i < 5; i++) b(3 + i, 0.41 + y, z - 1.4, 0.85, 0.63, 1.4, 0xa17857);
  } else if (job.progress < 0.75) {
    if (p.row.building && job.label !== "repair") {
      const x = -p.width * 0.4,
        z0 = p.depth * 0.33,
        mast = p.row.kind === "stadium" ? 34 : 17;
      const gold = 0xebad29;
      use("paint");
      for (const e of [-1, 1]) b(x + e * 0.53, mast * 0.5, z0, 0.17, mast, 0.75, gold);
      for (let h = 1; h < mast; h += 1.5) b(x, h, z0, 1.88, 0.13, 0.17, gold, 0, h % 3 === 1 ? 0.94 : -0.94);
      b(x + 6, mast, z0, 22, 0.65, 0.7, gold);
      b(x - 3.8, mast - 0.66, z0, 2, 1.42, 1.45, steel);
      b(x + 1, mast - 1, z0, 1.6, 1.8, 1.65, pale);
      b(x + 13, mast * 0.825, z0, 0.08, mast * 0.35, 0.08, steel);
      b(x + 13, mast * 0.65, z0, 0.43, 0.61, 0.43, gold);
    }
    const top = p.row.kind === "stadium" ? 18 : p.row.kind === "pitch" || p.row.kind === "training_ground" ? 3 : 7;
    use("steel");
    for (let i = -9; i <= 9; i += 3) {
      b(i, top / 2, z - 0.5, 0.12, top, 0.12, trim);
      if (i < 9) b(i + 1.5, top * 0.55, z - 0.5, 4.29, 0.09, 0.09, trim, 0, i % 2 ? 0.78 : -0.78);
    }
    use("timber");
    for (let j = 2; j < top; j += 2) b(0, j, z - 0.5, 18, 0.15, 0.95, 0x9a775b);
  } else {
    use("paint");
    for (let i = -4; i <= 4; i++) b(i * 2, 2.25, z, 0.16, 0.2, 0.16, 0xb8e965);
  }
}

// Small improvements share one batch per site, including the engraved
// utility routes. They have no implicit effect on match or training odds.
export function infrastructure(scene: T.Scene, plan: Plan, palette: Palette) {
  const s = new Structure(palette),
    { box: b, use } = s;
  use("concrete");
  for (const a of plan.parcels) {
    for (const d of [-1, 1]) {
      b(a.x + (d * a.width) / 2, 0.13, a.z, 0.18, 0.29, a.depth, trim);
      b(a.x, 0.13, a.z + (d * a.depth) / 2, a.width, 0.29, 0.18, trim);
    }
  }
  for (const { rect, item, work } of plan.improvements) {
    const { x, z, width, depth } = rect;
    const f = item.feature,
      vertical = item.pose.turn === 1;
    const len = item.length;
    const part = (along: number, y: number, across: number, l: number, h: number, w: number, c: number) =>
      b(x + (vertical ? across : along), y, z + (vertical ? along : across), vertical ? w : l, h, vertical ? l : w, c);
    if (f === "road" || f === "path" || f === "parking") {
      use(f === "path" ? "paving" : "asphalt");
      b(x, f === "road" ? 0.115 : 0.09, z, width, 0.13, depth, f === "path" ? 0xc9bda4 : asphalt);
      use("paint");
      if (f === "road") for (let d = 1; d < len - 1; d += 5) part(d - len / 2, 0.192, 0, 2, 0.025, 0.16, pale);
      if (f === "parking") for (let d = 0; d <= len; d += 2.5) part(d - len / 2, 0.17, 0, 0.12, 0.03, 11, pale);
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
        b(px, 3, pz, 0.18, 6, 0.18, steel);
        s.lamp(1, px, 6, pz, vertical ? 1.78 : 0.55, 0.22, vertical ? 0.55 : 1.78, warm);
        s.pool({ x: px, z: pz, height: 6, reach: 16, colour: warm, power: 0.9 });
      }
    }
    use("paint");
    if (work !== undefined) for (let d = work * len; d < len; d += 4) part(d - len / 2, 0.72, 0, 0.8, 1, 0.6, 0xff9024);
  }
  s.finish(scene);
}
