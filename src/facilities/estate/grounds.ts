import * as T from "three";
import { grass } from "../../screens/career/live/three/pitch";
import { Structure, pale, trim, steel, glass } from "./architecture";
import type { Lawns } from "./grass";
import { gold, scaffold } from "./works";
import type { Surface } from "./layers";
import { group, shade } from "./people";
import { dugout, fence, turnstiles } from "./props";
import { buildStands } from "../../screens/career/live/three/stands";
import type { Budget } from "../../screens/career/live/three/quality";
import type { Plan, Plot } from "./plan";

export function field(s: Structure, p: Plot, plan: Plan, resolution: number, lawns: Lawns) {
  const match = p.row.kind === "pitch",
    { box: b } = s;
  const l = match ? plan.length : 100,
    w = match ? plan.width : 65;
  const surface = match ? plan.ground?.surface : p.row.level >= 4 ? "hybrid" : "grass";
  const map = grass(l, w, "clear", p.row.condition, false, resolution, surface);
  lawns.pitch(s, map, l, w, surface);
  if (!match && p.row.level >= 3) s.pool({ x: 0, z: 0, height: 13, spread: [47, 28], reach: 24, colour: flood, power: 0.55 });
  for (const e of [-1, 1]) {
    const x = (e * l) / 2;
    for (const k of [-1, 1]) {
      b(x, 1.04, w * 0.5 * k, 0.05, 1.6, 0.05, pale);
      b(x + 0.25, 1.68, w * 0.5 * k, 0.46, 0.31, 0.012, 0xffc226);
    }
    if (!match) {
      fence(s, [-40, e * 40], [40, e * 40], 0, 3.2, steel, 4);
      dugout(s, e * 12, 0.1, w / 2 + 3, 9, plan.primary, p.row.level >= 2);
      if (p.row.level >= 3) for (const k of [-1, 1]) mast(s, e * 56, k * 37, 14 + p.row.level);
    } else if (!plan.bowl) {
      // Perimeter hoardings stay clear of the goals.
      b(0, 0.85, e * (w / 2 + 5), l + 6, 1.2, 0.2, plan.primary);
      b(e * (l / 2 + 5), 0.85, 0, 0.2, 1.2, w + 6, plan.primary);
    }
  }
}

const flood = 0xf4f6ff;
/** Floodlight mast: a tapering tube with a ladder, and lamps on two crossbars. */
function mast(s: Structure, x: number, z: number, h: number) {
  const { box: b, use, pipe } = s;
  use("concrete");
  b(x, 0.15, z, 1.5, 0.5, 1.5, 0x9b9a94);
  use("steel");
  for (const [from, to, r] of [
    [0.3, 0.36, 0.42],
    [0.3, h * 0.36, 0.23],
    [h * 0.36, h * 0.7, 0.18],
    [h * 0.7, h + 1.3, 0.13],
  ])
    pipe([x, from, z], [x, to, z], r, 0x7f898f);
  for (const y of [h - 0.85, h, h + 0.85]) pipe([x - 2.6, y, z], [x + 2.6, y, z], 0.06, 0x7f898f);
  for (let i = -2; i <= 2; i++)
    for (let j = -1; j <= 1; j++) {
      const y = h + j * 0.85;
      use("paint");
      b(x + i, y, z, 0.8, 0.62, 0.3, 0x3d464c);
      s.lamp(1.4, x + i, y, z, 0.7, 0.52, 0.34, flood);
    }
  s.near(() => {
    use("steel");
    for (const e of [-0.19, 0.19]) pipe([x + e, 2.4, z + 0.3], [x + e, h - 1, z + 0.3], 0.015, 0x9aa2a6);
    for (let y = 2.6; y < h - 1; y += 0.3) pipe([x - 0.19, y, z + 0.3], [x + 0.19, y, z + 0.3], 0.011, 0x9aa2a6);
    b(x, 1.2, z + 0.24, 0.24, 0.6, 0.02, 0x6d777d);
  });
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

/** Scaffold and hoardings of the match are a few plain boxes. The estate builds its own between the same posts. */
const post = 0xafb4b5,
  temporary = new Set([post, 0x6d767d, 0xb8bfc1, 0x303744, 0xffac26]);
/** One shut bay of a stand: scaffold and a hoarding towards the pitch, and scaffold on the outer wall. */
function shutBay(s: Structure, left: T.Matrix4, right: T.Matrix4, walls: T.Matrix4[], outside: boolean) {
  const [a, b, out, size] = [0, 1, 2, 3].map(() => new T.Vector3());
  a.setFromMatrixPosition(left);
  b.setFromMatrixPosition(right);
  out.setFromMatrixColumn(left, 2).normalize();
  const height = size.setFromMatrixScale(left).y,
    length = a.distanceTo(b),
    middle = a.add(b).multiplyScalar(0.5),
    yaw = Math.atan2(out.x, out.z);
  const at = (away: number, turn: number, build: () => void) =>
    s.turned(middle.x + out.x * away, middle.z + out.z * away, yaw + turn, build);
  at(-0.1, Math.PI, () => {
    scaffold(s, 0, 0.2, 0, length, height);
    const wide = length / 0.8;
    s.use("paint");
    for (let i = 0; i < 5; i++) s.box(((i - 2) / 5) * wide, 1.35, 0.5, wide / 5 - 0.03, 2.1, 0.04, 0xe4e4de);
    s.box(0, 2.46, 0.5, wide, 0.09, 0.12, gold);
    s.use("timber");
    for (const y of [0.6, 1.9]) s.box(0, y, 0.44, wide, 0.1, 0.06, 0xb08c5c);
  });
  if (outside) at(outerWall(walls, middle, out, length) + 1.7, 0, () => scaffold(s, 0, 0.15, 0, length, height * 0.8));
}
/** Metres from `middle` along `out` to the last wall that a person could touch. */
function outerWall(walls: T.Matrix4[], middle: T.Vector3, out: T.Vector3, width: number) {
  const at = new T.Vector3(),
    size = new T.Vector3();
  let wall = 0;
  for (const place of walls) {
    const { y } = at.setFromMatrixPosition(place);
    at.sub(middle);
    size.setFromMatrixScale(place);
    if (Math.abs(at.x * out.z - at.z * out.x) < width / 2 && y < 4 && size.z < 3) wall = Math.max(wall, at.dot(out) + size.z / 2);
  }
  return wall;
}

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
    const posts: T.Matrix4[] = [],
      walls: T.Matrix4[] = [];
    for (const part of root.children)
      if (part instanceof T.InstancedMesh && part.material instanceof T.MeshLambertMaterial)
        s.adopt(part, (colour, i) => {
          const place = new T.Matrix4();
          part.getMatrixAt(i, place);
          place.premultiply(new T.Matrix4().makeTranslation(root.position));
          (colour === post ? posts : walls).push(place);
          return temporary.has(colour) ? null : (standSurfaces.get(colour) ?? "paint");
        });
    s.root.add(root);
    for (let i = 0; i < posts.length; i += 2) shutBay(s, posts[i], posts[i + 1], walls, i % 4 === 0);
    // The gates of the main stand look at the plaza.
    const gates = outerWall(walls, new T.Vector3(), new T.Vector3(0, 0, 1), 40) + 1.8;
    if (!plan.bowl.closed[0]) for (const e of [-1, 1]) turnstiles(s, e * 14, 0.145, gates, 5);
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
      // Glass doors under a coloured band.
      const wide = size(depth) * 0.54;
      part(depth + 0.41, 3.35, wide, 0.7, 0.24, seat);
      use("glass");
      part(depth + 0.41, 1.5, wide, 3, 0.21, glass);
      use("steel");
      for (const k of [-0.5, -0.25, 0, 0.25, 0.5]) part(depth + 0.43, 1.5, 0.08, 3, 0.24, 0x202c37, wide * k);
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
  const figures = plan.statues.map((statue, i) => {
    const x = (i - (plan.statues.length - 1) / 2) * 6,
      z = 80,
      bronze = 0x785537;
    // A stepped plinth of stone with the name on a plate.
    use("concrete");
    b(x, 0.27, z, 3.3, 0.28, 3.1, 0xa7a49b);
    b(x, 0.52, z, 2.8, 0.24, 2.6, 0xb1aea5);
    b(x, 1.4, z, 2.25, 1.55, 2, 0x8f8d87);
    b(x, 2.2, z, 2.5, 0.16, 2.25, 0xb1aea5);
    s.sign(statue.honouree, x, 1.35, z + 1.012, 1.9, 0.36, "#46341c");
    use("steel");
    b(x, 1.35, z + 1, 1.98, 0.44, 0.02, 0x5e4a31);
    // Twice life size, like most of them.
    const pose = (["proud", "wave", "hands"] as const)[i % 3];
    const figure = { x, y: 2.28, z, yaw: 0, pose, build: i % 2, scale: 1.75, kit: statue.role !== "Manager", colours: {} };
    s.noShadow(() => s.shape(group([figure], true, bronze), "steel", bronze, 0.12));
    if (pose === "proud") s.shape(new T.SphereGeometry(0.2, 16, 12).translate(x - 0.17, 2.47, z + 0.75), "steel", bronze, 0.12);
    return figure;
  });
  if (figures.length) shade(s.root, s.palette, figures);
}
