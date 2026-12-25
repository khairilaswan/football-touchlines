import * as T from "three";
import { randomStream } from "../../screens/career/live/three/surfaces";
import { clusters, margin, sheet, solid, type Cluster } from "./leaves";
import { coat } from "./materials";

// Grows the trees of the estate: a trunk with bent limbs and shoots, and
// cards with a cluster of leaves where the shoots end. Metres throughout.

interface Kind {
  height: number;
  /** Half the width of the crown, and its share at 0 (lowest leaves) to 1 (top). */
  radius: number;
  outline: (t: number) => number;
  /** Lowest leaves, as a share of the height. */
  clear: number;
  /** Radius of the trunk above the roots. How far up it runs as one stem, as a share of the height. */
  trunk: number;
  stem: number;
  limbs: number;
  shoots: number;
  /** How steeply limbs leave the stem: at the bottom and the top, in radians above level. */
  rise: [number, number];
  /** Limbs and shoots that hang at their ends. */
  sag: number;
  /** Leaf cards of the full tree, their size and pictures. */
  cards: number;
  size: number;
  leaves: Cluster[];
  bark: T.ColorRepresentation;
}
const dome = (widest: number, top: number) => (t: number) =>
  t < widest ? 0.62 + 0.38 * Math.sin(((t / widest) * Math.PI) / 2) : Math.cos((((t - widest) / (1 - widest)) * Math.PI) / 2) ** top;

const kinds = {
  /** Street lime: a dense egg on a clear stem. */
  lime: {
    ...{ height: 8, radius: 2.7, outline: dome(0.34, 0.72), clear: 0.27, trunk: 0.13, stem: 0.9, limbs: 15, shoots: 5 },
    ...{ rise: [0.45, 1.15], sag: 0.1, cards: 820, size: 0.86, leaves: ["lime", "beech"], bark: 0x6f665a },
  },
  /** Old plane or maple: a tall dome of several heads. */
  plane: {
    ...{ height: 14, radius: 5.4, outline: dome(0.42, 0.6), clear: 0.2, trunk: 0.33, stem: 0.5, limbs: 17, shoots: 7 },
    ...{ rise: [0.35, 1.2], sag: 0.12, cards: 1250, size: 1.34, leaves: ["maple", "lime"], bark: 0x7a7264 },
  },
  /** Oak: low, broad and craggy. */
  oak: {
    ...{ height: 12.6, radius: 6.5, outline: dome(0.36, 0.5), clear: 0.19, trunk: 0.42, stem: 0.42, limbs: 16, shoots: 8 },
    ...{ rise: [0.12, 1.05], sag: 0.02, cards: 1250, size: 1.3, leaves: ["oak"], bark: 0x5f564b },
  },
  /** Birch: slim and airy, with hanging twigs. */
  birch: {
    ...{ height: 9.4, radius: 2.1, outline: dome(0.3, 1.05), clear: 0.24, trunk: 0.105, stem: 1, limbs: 18, shoots: 4 },
    ...{ rise: [0.65, 1.1], sag: 0.42, cards: 860, size: 0.86, leaves: ["birch"], bark: 0xcfcabd },
  },
  /** Lombardy poplar: a column. */
  poplar: {
    ...{ height: 15, radius: 1.75, outline: dome(0.4, 0.62), clear: 0.09, trunk: 0.24, stem: 1, limbs: 30, shoots: 3 },
    ...{ rise: [1.05, 1.3], sag: -0.12, cards: 900, size: 0.98, leaves: ["poplar"], bark: 0x6d6456 },
  },
  /** Scots pine: a high, broken crown of dark clumps. */
  pine: {
    ...{ height: 15, radius: 3.6, outline: dome(0.45, 0.62), clear: 0.42, trunk: 0.24, stem: 0.96, limbs: 15, shoots: 6 },
    ...{ rise: [0.05, 0.75], sag: 0.05, cards: 780, size: 1.15, leaves: ["pine"], bark: 0x8a6248 },
  },
} satisfies Record<string, Kind>;
export type Species = keyof typeof kinds;
export const species = Object.keys(kinds) as Species[];
export const sizeOf = (name: Species) => kinds[name];

/** How much a card grows when only `share` of them stay, so that the crown keeps its cover. */
export const growth = (share: number) => share ** -0.37;

const up = new T.Vector3(0, 1, 0);

/** Flat arrays of one mesh. Cards and wood of a far tree go into the same one. */
export class Foliage {
  position: number[] = [];
  normal: number[] = [];
  uv: number[] = [];
  color: number[] = [];
  /** Openness to the sky, 0 to 1, or -1 for wood. How far it moves in the wind. */
  leaf: number[] = [];
  /** The way from the point that the card shrinks to, and its place in the order of cards. */
  card: number[] = [];
  index: number[] = [];

  /**
   * One cluster of leaves. `normal` is the way it faces, `rise` where its twigs point, and `shade` the
   * normal for the light.
   */
  cluster(o: {
    centre: T.Vector3;
    normal: T.Vector3;
    rise: T.Vector3;
    size: number;
    leaves: Cluster;
    shade: (at: T.Vector3) => T.Vector3;
    tint: T.Color;
    open: number;
    sway: number;
    order?: number;
    /** Point that stays in place when the card changes its size. */
    pivot?: T.Vector3;
    flip?: boolean;
  }) {
    const right = o.rise.clone().cross(o.normal).normalize(),
      top = o.normal.clone().cross(right).normalize(),
      face = o.normal.clone().normalize();
    const place = clusters.indexOf(o.leaves),
      first = this.position.length / 3,
      at = new T.Vector3();
    for (const [a, b] of [
      [-1, -1],
      [1, -1],
      [1, 1],
      [-1, 1],
    ]) {
      // Folded along one diagonal, so that no card is a flat board.
      at.copy(o.centre)
        .addScaledVector(right, (a * o.size) / 2)
        .addScaledVector(top, (b * o.size) / 2)
        .addScaledVector(face, a * b * o.size * 0.11);
      this.position.push(at.x, at.y, at.z);
      this.normal.push(...o.shade(at).toArray());
      const u = (o.flip ? -a : a) * (0.5 - margin) + 0.5;
      this.uv.push(
        ((place % sheet.columns) + u) / sheet.columns,
        (Math.floor(place / sheet.columns) + b * (0.5 - margin) + 0.5) / sheet.rows,
      );
      this.color.push(o.tint.r, o.tint.g, o.tint.b);
      this.leaf.push(o.open, o.sway);
      if (o.pivot) this.card.push(at.x - o.pivot.x, at.y - o.pivot.y, at.z - o.pivot.z, o.order ?? 0);
    }
    this.index.push(first, first + 1, first + 2, first, first + 2, first + 3);
  }

  /** A bent branch along `path`, with its `uv` in metres. */
  tube(
    path: (t: number) => T.Vector3,
    radius: (t: number) => number,
    sides: number,
    steps: number,
    tint: (t: number, a: number) => T.Color,
  ) {
    const first = this.position.length / 3,
      point = new T.Vector3(),
      way = new T.Vector3(),
      right = new T.Vector3(),
      front = new T.Vector3(),
      out = new T.Vector3();
    let along = 0;
    const last = path(0);
    for (let s = 0; s <= steps; s++) {
      const t = s / steps,
        r = radius(t);
      point.copy(path(t));
      way.subVectors(path(Math.min(1, t + 0.02)), path(Math.max(0, t - 0.02))).normalize();
      along += point.distanceTo(last);
      last.copy(point);
      right.set(way.y, -way.x, 0).addScaledVector(up, 1e-3).cross(way).normalize();
      front.crossVectors(way, right);
      for (let k = 0; k <= sides; k++) {
        const a = (k / sides) * Math.PI * 2;
        out.copy(right).multiplyScalar(Math.cos(a)).addScaledVector(front, Math.sin(a));
        this.position.push(point.x + out.x * r, point.y + out.y * r, point.z + out.z * r);
        this.normal.push(out.x, out.y, out.z);
        this.uv.push((k / sides) * Math.max(1, Math.round(radius(0) * 2 * Math.PI)), along);
        const c = tint(t, a);
        this.color.push(c.r, c.g, c.b);
        this.leaf.push(-1, 0);
        if (s && k) {
          const i = first + s * (sides + 1) + k;
          this.index.push(i - sides - 2, i - sides - 1, i, i - sides - 2, i, i - 1);
        }
      }
    }
  }

  build() {
    const geometry = new T.BufferGeometry();
    const add = (name: string, data: number[], size: number) =>
      data.length && geometry.setAttribute(name, new T.Float32BufferAttribute(data, size));
    add("position", this.position, 3);
    add("normal", this.normal, 3);
    add("uv", this.uv, 2);
    add("color", this.color, 3);
    add("leaf", this.leaf, 2);
    add("card", this.card, 4);
    geometry.setIndex(this.index);
    return geometry;
  }
}
export interface Tree {
  /** All leaf cards. The first `share` of them, grown, are the leaves of `far`. */
  leaves: T.BufferGeometry;
  wood: T.BufferGeometry;
  far: T.BufferGeometry;
}

const grown = new Map<string, Tree>();
/** The shape of a species. `share` of its cards are left on the tree for the distance. */
export function growTree(name: Species, share: number): Tree {
  const key = name + share;
  if (!grown.has(key)) grown.set(key, grow(name, share));
  return grown.get(key)!;
}

function grow(name: Species, share: number): Tree {
  const kind: Kind = kinds[name],
    random = randomStream((species.indexOf(name) + 1) * 90001),
    around = (width: number) => (random() - 0.5) * 2 * width;
  const { height, radius, outline, clear, trunk, stem, limbs, shoots, rise, sag, cards, size } = kind;
  const bottom = height * clear,
    crown = height - bottom;
  const lump = [random() * 6, random() * 6, random() * 6];
  /** Half the width of the crown at a height, in one direction. No tree is round. */
  const edge = (y: number, a: number) => {
    const t = T.MathUtils.clamp((y - bottom) / crown, 0, 1);
    return (
      radius *
      outline(t) *
      (1 + 0.11 * Math.sin(2 * a + lump[0]) + 0.09 * Math.sin(3 * a + lump[1] + t * 4) + 0.06 * Math.sin(5 * a + lump[2] - t * 7))
    );
  };
  const lean = [around(0.03), around(0.03), random() * 6];
  const axis = (y: number) =>
    new T.Vector3(
      (lean[0] * y + Math.sin(y * 0.55 + lean[2]) * 0.014 * height * Math.min(1, y / 3)) * 1,
      y,
      lean[1] * y + Math.cos(y * 0.47 + lean[2]) * 0.012 * height * Math.min(1, y / 3),
    );
  const curve = (a: T.Vector3, b: T.Vector3, c: T.Vector3) => {
    const bend = new T.QuadraticBezierCurve3(a, b, c);
    return (t: number) => bend.getPoint(t);
  };

  interface Branch {
    path: (t: number) => T.Vector3;
    length: number;
    thick: number;
    /** Middle of the clump of leaves on this limb. */
    clump: T.Vector3;
  }
  const arms: Branch[] = [],
    twigs: Branch[] = [];
  for (let i = 0; i < limbs; i++) {
    // Low limbs carry most of the crown, so more of them start low.
    const share = (i + 0.5) / limbs,
      level = share ** 0.92,
      a = i * 2.39996 + around(0.35);
    const y = bottom + crown * (0.05 + 0.9 * level),
      reach = edge(y, a) * (0.74 + random() * 0.16);
    const angle = T.MathUtils.lerp(rise[0], rise[1], level),
      from = T.MathUtils.clamp(
        y - Math.tan(Math.min(1.35, angle)) * reach,
        bottom * 0.86,
        Math.max(bottom * 0.9 + level * crown * stem * 0.9, bottom),
      );
    const start = axis(Math.min(from, height * stem)),
      end = new T.Vector3(Math.cos(a) * reach, y - sag * reach * 0.5, Math.sin(a) * reach).add(axis(y).setY(0));
    const middle = start
      .clone()
      .lerp(end, 0.5)
      .addScaledVector(up, (sag * 0.7 + 0.1) * reach + around(0.05 * reach));
    middle.x += around(0.12 * reach);
    middle.z += around(0.12 * reach);
    const path = curve(start, middle, end),
      length = start.distanceTo(end),
      thick = trunk * (0.2 + 0.32 * (1 - level)) * (stem < 0.6 ? 1.25 : 1);
    const clump = path(0.78);
    arms.push({ path, length, thick, clump });
    for (let j = 0; j < shoots; j++) {
      const t = 0.32 + (0.66 * (j + 0.5)) / shoots,
        root = path(t),
        way = path(t + 0.04)
          .sub(root)
          .normalize();
      way.applyAxisAngle(up, (j % 2 ? 1 : -1) * (0.55 + random() * 0.65)).addScaledVector(up, 0.12 + random() * 0.5 - sag);
      const long = Math.max(size * 0.9, length * (0.52 - 0.25 * t) * (0.75 + random() * 0.5));
      const tip = root.clone().addScaledVector(way.normalize(), long);
      // Nothing sticks out of the crown by more than a leaf.
      tip.y = Math.min(tip.y, height - size * 0.45);
      const a = Math.atan2(tip.z, tip.x),
        limit = edge(tip.y, a) * 0.95,
        wide = Math.hypot(tip.x, tip.z);
      if (wide > limit) tip.set((tip.x * limit) / wide, tip.y, (tip.z * limit) / wide);
      const knee = root
        .clone()
        .lerp(tip, 0.55)
        .addScaledVector(up, (0.08 + sag * 0.5) * long);
      tip.y -= sag * long * 0.5;
      twigs.push({ path: curve(root, knee, tip), length: root.distanceTo(tip), thick: thick * (0.42 - 0.16 * t), clump });
    }
  }

  // Leaves, on the outer part of shoots and limbs.
  const heart = new T.Vector3(0, bottom + crown * 0.4, 0);
  const total = twigs.reduce((sum, twig) => sum + twig.length ** 0.7, 0);
  interface Spray {
    centre: T.Vector3;
    way: T.Vector3;
    clump: T.Vector3;
  }
  const sprays: Spray[] = [];
  for (const twig of twigs) {
    const count = Math.max(1, Math.round((cards * twig.length ** 0.7) / total + around(0.4)));
    for (let k = 0; k < count; k++) {
      const t = 0.22 + 0.8 * Math.sqrt((k + random()) / count),
        centre = twig.path(Math.min(1.03, t)),
        way = twig.path(1).sub(twig.path(0.6)).normalize();
      const loose = size * 0.42;
      centre.add(new T.Vector3(around(loose), around(loose) * 0.8, around(loose)));
      sprays.push({ centre, way, clump: twig.clump });
    }
  }
  // The first ones stay in the distance, so they must lie evenly in the crown.
  // As many as the shader keeps: those with a place below `share`.
  const keep = Math.ceil(sprays.length * share);
  for (let i = 0; i < keep; i++) {
    let best = i,
      room = -1;
    for (let trial = 0; trial < 14; trial++) {
      const j = i + Math.floor(random() * (sprays.length - i));
      let near = Infinity;
      for (let k = 0; k < i; k++) near = Math.min(near, sprays[k].centre.distanceToSquared(sprays[j].centre));
      if (near > room) {
        room = near;
        best = j;
      }
    }
    [sprays[i], sprays[best]] = [sprays[best], sprays[i]];
  }
  const leaves = new Foliage(),
    far = new Foliage();
  const tint = new T.Color();
  sprays.forEach(({ centre, way, clump }, order) => {
    const out = centre.clone().sub(heart),
      a = Math.atan2(centre.z, centre.x),
      level = T.MathUtils.clamp((centre.y - bottom) / crown, 0, 1);
    // How near this spray is to the skin of the crown, from the sides and from above.
    const skin = Math.max(Math.hypot(centre.x, centre.z) / Math.max(0.5, edge(centre.y, a)), level ** 1.5);
    const open =
      T.MathUtils.lerp(0.46, 1, T.MathUtils.smoothstep(skin, 0.35, 0.95)) *
      T.MathUtils.lerp(0.72, 1, T.MathUtils.smoothstep(level, 0, 0.55));
    out.setY(out.y * 1.1).normalize();
    const normal = out
      .clone()
      .multiplyScalar(0.8)
      .add(new T.Vector3(around(0.75), around(0.7) + 0.25, around(0.75)))
      .normalize();
    const rising = way
      .clone()
      .addScaledVector(up, 0.35 - sag * 3)
      .add(new T.Vector3(around(0.5), around(0.35), around(0.5)));
    const wide = size * (0.78 + random() * 0.44);
    const light = 0.86 + random() * 0.28,
      young = random() * 0.5 + level * 0.3;
    tint.setRGB(light * (0.9 + young * 0.3), light * (0.96 + young * 0.1), light * (1.05 - young * 0.25));
    const shade = (at: T.Vector3) => {
      const lump = at.clone().sub(clump).normalize();
      return at.clone().sub(heart).normalize().multiplyScalar(0.62).addScaledVector(lump, 0.5).addScaledVector(normal, 0.18).normalize();
    };
    const card = {
      ...{ centre, normal, rise: rising, shade, tint, open },
      leaves: kind.leaves[Math.floor(random() * kind.leaves.length)],
      sway: 0.35 + 0.65 * skin,
      flip: random() < 0.5,
      pivot: centre.clone().addScaledVector(out, wide * 0.3),
    };
    leaves.cluster({ ...card, size: wide, order: order / sprays.length });
    if (order >= keep) return;
    const scale = growth(share);
    far.cluster({ ...card, centre: card.pivot.clone().addScaledVector(out, -wide * 0.3 * scale), size: wide * scale, pivot: undefined });
  });

  // Wood: bark for the full tree, a few plain sticks for the far one.
  const bark = new T.Color(kind.bark),
    shadeOf = new T.Color(),
    white = name === "birch",
    pine = name === "pine";
  const tone = (y: number, a: number) => {
    shadeOf.copy(bark);
    // Birch: dark scars across the white, and a black foot. Pine: orange above, grey below.
    if (white) {
      const scar = Math.sin(y * 9 + Math.sin(a * 2 + y) * 1.4) > 0.72 ? 0.45 : 1;
      shadeOf.multiplyScalar(scar * T.MathUtils.lerp(0.3, 1, T.MathUtils.smoothstep(y, 0.1, 1.3)));
    }
    if (pine) shadeOf.lerp(new T.Color(0x5b5048), 1 - T.MathUtils.smoothstep(y, height * 0.15, height * 0.5));
    return shadeOf;
  };
  const wood = new Foliage();
  const topY = height * (stem < 0.6 ? stem * 1.25 : stem * 0.96);
  const girth = (y: number) =>
    trunk * (1 + 0.75 * Math.exp(-y * 5)) * Math.max(0.08, (1 - y / (height * (stem < 0.6 ? 0.95 : 1.02))) ** 0.75);
  const stemPath = (t: number) => axis(-0.12 + (topY + 0.12) * t ** 1.35);
  const stemGirth = (t: number) => girth(Math.max(0, -0.12 + (topY + 0.12) * t ** 1.35));
  wood.tube(stemPath, stemGirth, 11, white ? 30 : 14, (t, a) => tone(topY * t ** 1.35, a));
  const limbTone = (path: Branch["path"]) => (t: number) => tone(Math.max(2, path(t).y), 0);
  for (const { path, thick } of arms) wood.tube(path, (t) => thick * (1.15 - 0.85 * t), 5, 6, limbTone(path));
  for (const { path, thick } of twigs) wood.tube(path, (t) => thick * (1 - 0.7 * t), 3, 2, limbTone(path));
  far.tube(stemPath, stemGirth, 5, 4, (t) => tone(topY * t ** 1.35, 0));
  // From afar white limbs would outshine the leaves.
  for (const { path, thick } of white ? [] : arms.slice(0, share < 0.1 ? 3 : 7))
    far.tube(path, (t) => thick * (1.15 - 0.85 * t), 3, 2, limbTone(path));

  const plain = far.build(),
    { uv, leaf } = plain.attributes;
  // The wood of the far tree reads one solid texel. Its colour is its own.
  for (let i = 0; i < uv.count; i++) if (leaf.getX(i) < 0) uv.setXY(i, ...solid);
  const trunkMesh = wood.build();
  trunkMesh.deleteAttribute("leaf");
  const colours = trunkMesh.attributes.color;
  coat(trunkMesh, "bark", 0xffffff);
  trunkMesh.setAttribute("color", colours);
  return { leaves: leaves.build(), wood: trunkMesh, far: plain };
}
