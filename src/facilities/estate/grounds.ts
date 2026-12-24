import * as T from "three";
import { grass } from "../../screens/career/live/three/pitch";
import { Structure, pale, trim, steel, glass } from "./architecture";
import type { Surface } from "./layers";
import { buildStands } from "../../screens/career/live/three/stands";
import type { Budget } from "../../screens/career/live/three/quality";
import type { Plan, Plot } from "./plan";

export function field(s: Structure, p: Plot, plan: Plan, resolution: number) {
  const match = p.row.kind === "pitch",
    { box: b, use } = s;
  const l = match ? plan.length : 100,
    w = match ? plan.width : 65;
  const map = grass(
    l,
    w,
    "clear",
    p.row.condition,
    false,
    resolution,
    match ? plan.ground?.surface : p.row.level >= 4 ? "hybrid" : "grass",
  );
  const pitch = new T.Mesh(new T.PlaneGeometry(l + 16, w + 16), new T.MeshStandardMaterial({ map, roughness: 0.92 }));
  pitch.rotation.x = -Math.PI / 2;
  pitch.position.y = 0.24;
  pitch.receiveShadow = true;
  s.root.add(pitch);
  if (!match && p.row.level >= 3) s.pool({ x: 0, z: 0, height: 13, spread: [47, 28], reach: 24, colour: flood, power: 0.55 });
  for (const e of [-1, 1]) {
    const x = (e * l) / 2;
    for (const k of [-1, 1]) {
      b(x, 1.46, 3.66 * k, 0.14, 2.44, 0.14, pale);
      b(x + e, 2.68, 3.66 * k, 2.1, 0.14, 0.14, pale);
      b(x, 1.1, w * 0.5 * k, 0.07, 1.7, 0.07, pale);
      b(x + 0.23, 1.77, w * 0.5 * k, 0.48, 0.37, 0.06, 0xffc226);
    }
    b(x, 2.68, 0, 0.15, 0.15, 7.46, pale);
    for (let z = -3.65; z < 3.67; z += 0.25) {
      b(x + e * 2, 1.45, z, 0.03, 2.44, 0.03, pale);
      b(x + e, 2.68, z, 2, 0.03, 0.03, pale);
    }
    for (let y = 0.32; y < 2.7; y += 0.24) b(x + e * 2, y, 0, 0.03, 0.03, 7.33, pale);
    if (!match) {
      use("steel");
      for (let i = -40; i <= 40; i += 8) b(i, 1.6, e * 40, 0.1, 3.2, 0.1, steel);
      b(0, 3.15, e * 40, 80, 0.09, 0.09, steel);
      use("paint");
      b(e * 12, 1, w / 2 + 3, 9, 1, 1.3, plan.primary);
      if (p.row.level >= 2) b(e * 12, 2.5, w / 2 + 3, 9, 0.16, 2.1, pale);
      if (p.row.level >= 3) for (const k of [-1, 1]) mast(s, e * 56, k * 37, 14 + p.row.level);
    } else if (!plan.bowl) {
      // Perimeter hoardings stay clear of the goals.
      b(0, 0.85, e * (w / 2 + 5), l + 6, 1.2, 0.2, plan.primary);
      b(e * (l / 2 + 5), 0.85, 0, 0.2, 1.2, w + 6, plan.primary);
    }
  }
}

const flood = 0xf4f6ff;
function mast(s: Structure, x: number, z: number, h: number) {
  const { box: b, use } = s;
  use("steel");
  b(x, h / 2, z, 0.46, h, 0.46, steel);
  b(x, h, z, 5.2, 2.8, 0.45, steel);
  for (let i = -2; i <= 2; i++) for (let j = -1; j <= 1; j++) s.lamp(1.4, x + i, h + j * 0.85, z, 0.87, 0.65, 0.53, flood);
}

// The match batches its stands by colour alone. Every colour that `buildStands`
// uses for something other than painted or plastic parts is listed here.
const standColours: [Surface, number[]][] = [
  ["brick", [0x894a39]],
  ["concrete", [0xb5babc, 0x202938, 0x19202c, 0x1c2531, 0x69717a, 0x434f61, 0x32404f, 0x111c29, 0xb8b5a9, 0xe9dcc0]],
  ["cladding", [0x43556a, 0x757c80, 0xd0dbe4, 0x738394, 0x435068, 0x151f2b, 0x152132]],
  ["glass", [0x1d2b3a, 0x7a9eac, 0x384c58, 0x30495b, 0x203847]],
  ["timber", [0x6d767d]],
  [
    "steel",
    [
      0x4e3830, 0x98aabb, 0x515c65, 0xb8bdc1, 0x9ba1a5, 0xb5b7b5, 0xb4bcc3, 0xabb4bf, 0xd1dae3, 0xa7b0b7, 0x92b8cc, 0xafb4b5, 0xb8bfc1,
      0x637486, 0x98a9b7, 0x758395, 0x81909e, 0x8a98a6, 0x657386, 0x919fad, 0x718196, 0x384552, 0xb2bdcb, 0x4a546b, 0x8191a7, 0xa2abb2,
      0xabb6b9, 0x414852,
    ],
  ],
];
const standSurfaces = new Map(standColours.flatMap(([surface, colours]) => colours.map((c) => [c, surface] as const)));

export function stadium(s: Structure, p: Plot, plan: Plan, budget: Budget) {
  const { length: l, width: w, ground: g } = plan,
    { box: b, use } = s;
  if (plan.bowl) {
    const stands = new T.Scene();
    const home = {
      name: plan.club,
      club_id: plan.seed,
      short_name: plan.club.slice(0, 3),
      kit_primary: plan.primary,
      kit_secondary: plan.secondary,
    };
    buildStands(
      stands,
      {
        home,
        away: { ...home, name: "Visitors", short_name: "AWY", kit_primary: plan.secondary },
        stadium: g?.name ?? plan.club,
        attendance: 0,
        away_attendance: 0,
        visuals: { capacity: g?.capacity ?? 0, covered_pct: g?.covered_pct ?? 0, bowl: plan.bowl },
      },
      l,
      w,
      false,
      null,
      budget,
    );
    const root = new T.Group();
    root.position.set(-l / 2, 0.2, -w / 2);
    root.add(...stands.children.slice());
    for (const part of root.children)
      if (part instanceof T.InstancedMesh && part.material instanceof T.MeshLambertMaterial)
        s.adopt(part, (colour) => standSurfaces.get(colour) ?? "paint");
    s.root.add(root);
    root.traverse((o) => {
      if (o instanceof T.Mesh && o.material instanceof T.MeshBasicMaterial && o.material.map?.name === "floodlights")
        o.material.userData.glow = [1, 9];
    });
    // The lamps hang below the roof and leave it dark.
    const height = new T.Box3().setFromObject(root).max.y * 0.86;
    s.pool({ x: 0, z: 0, height, spread: [l / 2, w / 2], reach: 40, colour: flood, power: 0.6 });
    use("paving");
    b(0, 0.07, 0, Math.min(l + 64, 189), 0.15, Math.min(w + 64, 153), 0x94958e);
  } else {
    const capacity = g?.capacity ?? p.row.level * 4500,
      large = capacity >= 18000;
    const depth = Math.min(24, 6 + Math.sqrt(Math.max(0, capacity)) * 0.082);
    const h = depth * 0.67 + 2 + p.row.level * 0.53;
    const roofDepth = depth * Math.min(1.08, (g?.covered_pct ?? 65) / 86);
    s.pool({ x: 0, z: 0, height: h, spread: [l / 2, w / 2], reach: depth + 14, colour: flood, power: 0.6 });
    const seat = plan.primary,
      roof = 0xd5d9db;
    const radius = 8,
      rows = Math.floor(depth / 1.15);
    use("paving");
    b(0, 0.065, 0, Math.min(189, l + 2 * (depth + 10)), 0.15, Math.min(153, w + 2 * (depth + 10)), 0x94958e);

    // Local Z always points out of the bowl. Each corner panel widens
    // towards the back of the tier, leaving an uninterrupted seating rake.
    function bay(x: number, z: number, yaw: number, span: number, arc: boolean, i: number) {
      const X = Math.sin(yaw),
        Z = Math.cos(yaw);
      const size = (out: number) => (arc ? span * (1 + out / radius) : span);
      const part = (out: number, y: number, width: number, height: number, d: number, c: T.ColorRepresentation, offset = 0, tilt = 0) =>
        b(x + X * out + Z * offset, y, z + Z * out - X * offset, width, height, d, c, yaw, 0, tilt);
      for (let r = 0; r < rows; r++) {
        const out = ((r + 0.5) * depth) / rows,
          y = 1 + r * 0.57;
        use("paint");
        part(out, y / 2, size(out) + 0.03, y, depth / rows + 0.03, r % 7 === 6 ? plan.secondary : seat);
        use("concrete");
        if (!arc) part(out, y + 0.04, 0.88, 0.1, depth / rows + 0.02, trim, span * 0.44);
      }
      use("cladding");
      part(depth, h * 0.45, size(depth), h * 0.9, 0.74, steel);
      use("glass");
      part(depth + 0.41, h * 0.7, size(depth), h * 0.22, 0.17, glass);
      use("paint");
      part(depth + 0.5, h * 0.52, size(depth), 0.61, 0.24, seat);
      part(depth + 0.41, 1.85, size(depth) * 0.54, 3.7, 0.21, 0x202c37);
      use("concrete");
      for (const offset of [-0.46, 0, 0.46]) {
        part(depth + 0.64, h * 0.46, 0.32, h * 0.92, 0.51, pale, size(depth) * offset);
      }
      if (roofDepth > 0) {
        const inner = depth - roofDepth;
        const panels = arc ? 10 : 1;
        use("cladding");
        for (let k = 0; k < panels; k++) {
          const d = roofDepth / panels,
            out = inner + d * (k + 0.5);
          part(out, h + (depth - out) * 0.07, size(out + d / 2) + 0.04, 0.45, d + 0.04, roof, 0, 0.07);
        }
        use("paint");
        part(inner, h + roofDepth * 0.07, size(inner), 0.91, 0.4, seat);
        use("steel");
        if (!arc) {
          part(depth - roofDepth / 2, h + 0.5 + roofDepth * 0.035, 0.23, 0.56, roofDepth + 0.4, trim, span * 0.47, 0.07);
          if (large) {
            part(depth, h + 1, 0.26, 4, 0.34, steel, span * 0.47);
            part(
              depth - roofDepth * 0.5,
              h + 1.96 + roofDepth * 0.035,
              0.14,
              0.17,
              roofDepth + 0.45,
              steel,
              span * 0.47,
              -Math.atan(2.2 / roofDepth),
            );
          }
          if (i % 3 === 1)
            part(depth - roofDepth * 0.81, h + 0.28 + roofDepth * 0.057, span * 0.82, 0.08, roofDepth * 0.26, 0x93a8b2, 0, 0.07);
        }
      }
    }
    for (const e of [-1, 1]) {
      const n = Math.round(l / 9),
        m = Math.round(w / 9);
      for (let i = 0; i < n; i++) bay(((i + 0.5) / n - 0.5) * l, e * (w / 2 + radius), e === 1 ? 0 : Math.PI, l / n, false, i);
      for (let i = 0; i < m; i++) bay(e * (l / 2 + radius), ((i + 0.5) / m - 0.5) * w, (e * Math.PI) / 2, w / m, false, i);
      for (const k of [-1, 1]) {
        if (large) {
          const segments = 7,
            step = (Math.PI * 0.5) / segments;
          for (let i = 0; i < segments; i++) {
            const a = (e === 1 ? 0 : Math.PI) + k * (i + 0.5) * step;
            const x = (k * e * l) / 2 + Math.sin(a) * radius,
              z = (e * w) / 2 + Math.cos(a) * radius;
            bay(x, z, a, 2 * radius * Math.tan(step / 2), true, i);
          }
        }
        mast(s, e * (l / 2 + depth * 0.72 + 7), k * (w / 2 + depth * 0.72 + 7), h + 8);
      }
      const z = e * (w / 2 + depth + 9.1);
      use("paint");
      b(0, h * 0.68, z, 40, 3.55, 0.6, plan.primary);
      s.sign(g?.name || plan.club, 0, h * 0.68, z + 0.34 * e, 38, 3.4, plan.primary, e === 1 ? 0 : Math.PI);
      b(0, h * 0.43, z + e * 1.7, 41, 0.32, 5, pale);
    }
  }
  // Bronze tributes in the forecourt, one per honouree (six maximum).
  plan.statues.forEach((statue, i) => {
    const x = (i - (plan.statues.length - 1) / 2) * 6,
      z = 80,
      bronze = 0x785537;
    use("concrete");
    b(x, 1.14, z, 2.55, 2.25, 2.3, steel);
    s.sign(statue.honouree, x, 1.25, z + 1.17, 2.4, 0.44, "#46341c");
    use("steel");
    for (const e of [-1, 1]) {
      b(x + 0.29 * e, 2.98, z, 0.32, 1.46, 0.4, bronze, 0, 0.1 * e);
      b(x + 0.67 * e, 4.45, z, 0.27, 1.48, 0.32, bronze, 0, -e * 0.68);
    }
    b(x, 3.99, z, 0.96, 1.19, 0.65, bronze);
    s.solid(new T.SphereGeometry(0.34, 10, 8), "steel", bronze).position.set(x, 4.95, z);
  });
}
