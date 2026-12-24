import * as T from "three";
import { RoundedBoxGeometry } from "three/examples/jsm/geometries/RoundedBoxGeometry.js";
import { Blocks, texture } from "../../screens/career/live/three/surfaces";
import { surfaces, type Surface } from "./layers";
import type { Pool } from "./lighting";
import { coat, type Palette } from "./materials";
import type { Plan, Plot } from "./plan";
import type { Hedge } from "./trees";

export const steel = 0x435461,
  glass = 0x274659,
  pale = 0xe3e3db,
  trim = 0xb3b9b9,
  warm = 0xffd9a0,
  asphalt = 0x545d64;

/** How weathered a plot looks, 0 to 1. Repair brings the shine back. An empty plot has nothing to weather. */
export const wearOf = ({ row }: Plot) => (row.level ? Math.max(0, 85 - row.condition) / 85 : 0);

// Local coordinates in metres, with the entrance facing positive Z.
// Every structural part of a building shares one instanced draw.
export class Structure {
  readonly root = new T.Group();
  private readonly parts = new Blocks();
  private readonly finishes: number[] = [];
  private surface: Surface = "paint";
  constructor(
    private readonly palette: Palette,
    /** Dirt, stains and rust on the following boxes, 0 to 1. */
    public wear = 0,
  ) {}
  /** What the following boxes are made of. */
  readonly use = (surface: Surface) => {
    this.surface = surface;
  };
  readonly box = (...part: Parameters<Blocks["add"]>) => {
    this.parts.add(...part);
    this.finishes.push(surfaces.indexOf(this.surface), this.wear);
  };
  /** A box that shines at dusk. A `power` of 1 is a street lamp. */
  lamp(power: number, ...part: Parameters<Blocks["add"]>) {
    const { surface, wear } = this;
    this.surface = "paint";
    this.wear = -power;
    this.box(...part);
    Object.assign(this, { surface, wear });
  }
  /** Light on the ground and on whatever stands there. It needs no real lamp, see `Pool`. */
  pool(pool: Pool) {
    (this.root.userData.pools ??= []).push(pool);
  }
  /** Clipped plants: a dark core, and leaves that `hedgerows` adds for the whole site. */
  hedge(hedge: Hedge) {
    const { x, y, z, width, height, depth, colour } = hedge,
      { surface } = this;
    this.surface = "soil";
    this.box(x, y - 0.12, z, width - 0.4, height - 0.24, depth - 0.4, new T.Color(colour).multiplyScalar(0.55));
    this.surface = surface;
    (this.root.userData.hedges ??= []).push(hedge);
  }
  /** A mesh of its own for a rounded or free shape. See `coat` about its `uv`. */
  solid(geometry: T.BufferGeometry, surface: Surface, colour: T.ColorRepresentation) {
    const mesh = new T.Mesh(coat(geometry, surface, colour, this.wear), this.palette.solid);
    mesh.castShadow = mesh.receiveShadow = true;
    this.root.add(mesh);
    return mesh;
  }
  /** Take over boxes that other code has batched, and tell the surface of each from its colour. */
  adopt(mesh: T.InstancedMesh, surfaceOf: (colour: number) => Surface) {
    const tone = new T.Color(),
      finishes = new Float32Array(mesh.count * 2);
    for (let i = 0; i < mesh.count; i++) {
      mesh.getColorAt(i, tone);
      finishes.set([surfaces.indexOf(surfaceOf(tone.getHex())), this.wear], i * 2);
    }
    this.dress(mesh, finishes);
  }
  private dress(mesh: T.InstancedMesh, finishes: Float32Array) {
    mesh.geometry.setAttribute("finish", new T.InstancedBufferAttribute(finishes, 2));
    mesh.material = this.palette.box;
  }
  finish(parent: T.Object3D) {
    const mesh = this.parts.build(this.root, true);
    if (mesh) {
      this.dress(mesh, new Float32Array(this.finishes));
      mesh.castShadow = mesh.receiveShadow = true;
    }
    parent.add(this.root);
  }
  sign(label: string, x: number, y: number, z: number, width: number, height: number, colour: string, yaw = 0) {
    const ink = new T.Color(colour);
    const map = texture(512, 64, (g) => {
      g.fillStyle = colour;
      g.fillRect(0, 0, 512, 64);
      g.fillStyle = ink.r * 0.21 + ink.g * 0.72 + ink.b * 0.07 > 0.45 ? "#092030" : "#fff";
      g.textAlign = "center";
      g.textBaseline = "middle";
      g.font = "bold 43px sans-serif";
      g.fillText(label.toUpperCase(), 256, 34, 472);
    });
    const material = new T.MeshStandardMaterial({ map, roughness: 0.5, emissive: 0xffffff, emissiveMap: map });
    material.userData.glow = [0, 0.75];
    const panel = new T.Mesh(new T.PlaneGeometry(width, height), material);
    panel.position.set(x, y, z);
    panel.rotation.y = yaw;
    this.root.add(panel);
  }
}

export function building(s: Structure, p: Plot, plan: Plan) {
  const { kind, level, name } = p.row,
    { box: b, use } = s;
  const colour = plan.primary;
  const guest = kind === "guest_house",
    office = kind === "office",
    medical = kind === "medical_centre",
    gym = kind === "gym";
  const cafe = kind === "canteen",
    shop = kind === "club_shop";
  const floors = 1 + (guest || office ? Math.floor(level / 2) : medical && level >= 4 ? 1 : 0);
  const h = gym ? 6 + level * 0.65 : shop ? 5.6 : 4.5,
    height = h * floors;
  const w = p.width * (0.45 + 0.076 * level),
    d = p.depth * (0.46 + 0.057 * level);
  const wall = level < 3 ? 0x9c6451 : medical ? 0xf2f5ef : 0xcac9c0,
    masonry = level < 3 ? "brick" : gym ? "cladding" : "render";
  const roof = level > 3 ? 0xd5d6d2 : 0x7a838c;
  use("paving");
  b(0, 0.07, 0, w + 3, 0.18, d + 3, 0xb8b7ae);
  b(0, 0.06, (p.depth + d) / 4, 5, 0.14, (p.depth - d) / 2, trim);
  use(masonry);
  b(0, height / 2, 0, w, height, d, wall);
  use("concrete");
  b(0, 0.45, 0, w + 0.18, 0.65, d + 0.18, steel);
  // Ribbon glazing, mullions and recessed balcony railings.
  const bays = Math.max(3, Math.floor(w / 3));
  for (let f = 0; f < floors; f++) {
    const y = f * h;
    for (const end of [-1, 1]) {
      const z = end * d * 0.5;
      for (let k = 0; k < bays; k++) {
        const x = w * ((k + 0.5) / bays - 0.5);
        use("glass");
        b(x, y + h * 0.5, z, w / bays - (level < 3 ? 0.8 : 0.18), h * 0.55, 0.16, glass);
        use("steel");
        b(x, y + h * 0.5, z, 0.08, h * 0.55, 0.22, trim);
        if (guest && f > 0) {
          use("concrete");
          b(x, y + 0.13, z + 0.7 * end, w / bays - 0.12, 0.22, 1.6, pale);
          use("steel");
          b(x, y + 0.65, z + end * 1.46, w / bays - 0.12, 0.8, 0.1, 0x627583);
        }
      }
      use("glass");
      b(end * w * 0.5, y + h * 0.5, 0, 0.14, h * 0.47, d * 0.76, glass);
      use(masonry);
      for (let z = -d * 0.38; z <= d * 0.38; z += 2) b(end * w * 0.5, y + h * 0.5, z, 0.34, h * 0.63, 0.18, wall);
    }
    use(f === floors - 1 ? "paint" : "concrete");
    b(0, y + h - 0.33, 0, w + 0.4, 0.48, d + 0.4, f === floors - 1 ? colour : trim);
  }
  use("cladding");
  b(0, height, 0, w + 0.9, 0.32, d + 0.9, roof);
  use("steel");
  for (let x = -w * 0.48; x < w * 0.49; x += 1.55) b(x, height + 0.19, 0, 0.052, 0.07, d + 0.9, trim);
  if (gym || (level >= 4 && kind !== "locker_room" && !guest)) {
    use("glass");
    for (let i = 0; i < 4; i++)
      b((i - 1.5) * w * 0.215, height + 0.62, -d * 0.17, w * 0.205, 0.16, d * 0.43, gym ? 0x77969f : 0x334e63, 0, 0, -0.05);
  }
  use("steel");
  for (let n = 0; n < level && kind !== "locker_room" && !guest; n++) {
    b(-w * 0.37 + n * 1.6, height + 0.5, d * 0.28, 1.35, 0.7, 1.35, trim);
    b(-w * 0.37 + n * 1.6, height + 0.861, d * 0.28, 1, 0.04, 1, steel);
  }
  if (kind === "locker_room" || guest) {
    use(level < 3 ? "rooftile" : "cladding");
    for (const end of [-1, 1]) b(0, height + d * 0.054 + 0.4, end * d * 0.255, w + 1, 0.23, d * 0.542, steel, 0, 0, 0.21 * end);
    b(0, height + d * 0.108 + 0.48, 0, w + 1, 0.22, 0.52, trim);
  }
  if (shop) {
    use("paint");
    b(0, 4.18, d * 0.5 + 1.51, w, 0.24, 3.56, colour);
    for (const end of [-1, 1]) {
      use("steel");
      b(end * w * 0.455, 2.1, d * 0.5 + 2.93, 0.2, 4.1, 0.2, steel);
      use("paint");
      b(end * w * 0.29, 1.1, d * 0.5 + 1, 2.25, 1.9, 0.43, colour);
    }
  }
  // Offset entrance, timber fins and cantilevered canopy.
  const entry = shop ? 0 : -w * 0.17;
  use("paving");
  b(entry * 0.5, 0.077, d * 0.5 + 2.1, Math.abs(entry) + 5, 0.19, 4.5, trim);
  if (!cafe)
    for (const end of [-1, 1]) {
      use("concrete");
      b(end * w * 0.36, 0.5, d * 0.5 + 2, w * 0.19, 0.83, 1.25, steel);
      s.hedge({ x: end * w * 0.36, y: 1.17, z: d * 0.5 + 2, width: w * 0.18, height: 0.74, depth: 1.11, colour: 0x3d5a2e });
    }
  use("cladding");
  b(entry, 1.88, d / 2, 5, 3.7, 1.5, steel);
  use("glass");
  b(entry, 1.55, d / 2 + 0.8, 3.3, 2.95, 0.2, glass);
  use("steel");
  b(entry, 1.55, d / 2 + 0.93, 0.08, 2.95, 0.07, trim);
  use("concrete");
  b(entry, 3.45, d / 2 + 1.65, 6, 0.23, 3.5, pale);
  s.lamp(0.7, entry, 3.32, d / 2 + 2.1, 4.6, 0.05, 0.22, warm);
  s.pool({ x: entry, z: d / 2 + 2.1, height: 3.3, spread: [2, 0.3], reach: 9, colour: warm, power: 1.1 });
  // What the windows spill around the house.
  s.pool({ x: 0, z: 0, height, spread: [w / 2, d / 2], reach: 7, colour: warm, power: 0.1 });
  use(level >= 3 ? "timber" : "paint");
  for (let i = 0; i < 6; i++)
    b(w * 0.37 + i * 0.37, height * 0.49, d / 2 + 0.18, 0.17, height * 0.92, 0.51, level >= 3 ? 0xac805a : colour);
  s.sign(shop ? plan.club : name, entry, 3.97, d / 2 + 0.82, Math.min(w * 0.7, 9), 1.06, plan.primary);
  if (medical) {
    use("paint");
    b(w * 0.22, height * 0.55, d / 2 + 0.15, 3, 3, 0.3, pale);
    for (const k of [0, 1]) b(w * 0.22, height * 0.55, d / 2 + 0.33, k ? 0.7 : 2.2, k ? 2.2 : 0.7, 0.14, 0x158564);
  }
  if (cafe) {
    use("timber");
    b(0, 0.13, d / 2 + 3, w, 0.16, 5.5, 0xb18d67);
    for (let x = 2; x < w * 0.47; x += 4) {
      use("steel");
      b(x, 0.68, d / 2 + 3.5, 2.1, 0.17, 1.25, steel);
      b(x, 1.41, d / 2 + 3.5, 0.13, 2.55, 0.13, steel);
      use("fabric");
      b(x, 2.7, d / 2 + 3.5, 2.8, 0.18, 2.8, pale);
    }
  }
  if (office && level > 2) {
    use("glass");
    b(w * 0.38, height * 0.56, 0, w * 0.25, height * 1.1, d + 0.92, glass);
    use("paint");
    for (let i = 0; i < 6; i++) b(w * (0.26 + 0.048 * i), height * 0.56, d / 2 + 0.5, 0.13, height * 1.12, 0.28, pale);
  }
}

function coach(s: Structure, p: Plot, plan: Plan) {
  const { box: b, use } = s,
    l = 6 + p.row.level * 1.55,
    h = 2.1 + p.row.level * 0.31;
  use("asphalt");
  b(0, 0.05, 0, p.width, 0.12, p.depth, asphalt);
  use("paint");
  for (const z of [-2, 2]) b(0, 0.13, z, 18, 0.035, 0.12, pale);
  s.pool({ x: l / 2 + 5, z: 0, height: 2.4, spread: [4, 1.2], reach: 5, colour: 0xfff0d0, power: 0.8 });
  function shell(length: number, height: number, depth: number, y: number, surface: Surface, colour: T.ColorRepresentation) {
    const body = s.solid(new RoundedBoxGeometry(length, height, depth, 2, 0.26), surface, colour);
    (body.geometry.attributes.uv as T.BufferAttribute).applyMatrix3(new T.Matrix3().makeScale(length, height));
    body.position.y = y;
  }
  shell(l, h, 2.65, h * 0.5 + 0.4, "paint", plan.primary);
  shell(l + 0.12, h * 0.56, 2.74, h * 0.71 + 0.38, "glass", 0x192b38);
  shell(l - 0.25, 0.4, 2.56, h + 0.31, "paint", pale);
  b(0, h + 0.61, 0, l * 0.45, 0.26, 1.7, trim);
  b(0, h * 0.46 + 0.36, 0, l - 0.08, 0.11, 2.73, plan.secondary);
  b(l / 2, 0.87, 0, 0.14, 0.63, 1.12, steel);
  b(l / 2 + 0.08, 0.67, 0, 0.04, 0.16, 0.68, 0xffda6b);
  for (let i = 0; i < 3; i++) b(l / 2 + 0.08, 0.88 + i * 0.1, 0, 0.03, 0.04, 1, pale);
  use("glass");
  b(l / 2, 1.69, 0, 0.13, 1.03, 2.18, 0x182739);
  use("paint");
  for (let i = 0; i < 5; i++) b(-l / 2 + 0.69 + i * 0.15, 1.02, 0, 0.07, 0.52, 2.68, steel);
  b(l / 2 - 0.63, 1.78, -1.33, 0.88, 2.6, 0.1, 0x142433);
  b(l / 2 - 0.62, 1.81, -1.39, 0.06, 2.67, 0.06, steel);
  for (let x = 1 - l / 2; x < l * 0.5; x += 1.45) b(x, h * 0.75 + 0.34, 0, 0.09, h * 0.46, 2.78, steel);
  for (const e of [-1, 1]) {
    b(l / 2 - 0.33, h + 0.01, e * 1.52, 0.13, 0.14, 0.65, steel);
    b(l / 2 - 0.33, h - 0.27, e * 1.79, 0.17, 0.59, 0.26, 0x1e3038);
    s.lamp(0.25, -l / 2, 0.94, e * 0.94, 0.12, 0.6, 0.21, 0xc13128);
    b(0, 0.47, e * 1.26, l - 0.51, 0.12, 0.11, steel);
    s.lamp(0.9, l * 0.5, 0.94, e * 0.92, 0.1, 0.25, 0.5, 0xfff6d5);
    s.sign(plan.club, 0, h * 0.26 + 0.38, e * 1.34, l * 0.46, 0.74, plan.primary, e === 1 ? 0 : Math.PI);
    for (const x of p.row.level >= 4 ? [l * 0.34, -l * 0.31, -l * 0.31 + 1.29] : [l * 0.34, -l * 0.31]) {
      for (const hub of [false, true]) {
        const r = hub ? 0.28 : 0.53;
        const tire = new T.Mesh(
          new T.CylinderGeometry(r, r, hub ? 0.44 : 0.4, 16),
          new T.MeshStandardMaterial({ color: hub ? trim : 0x242834, roughness: hub ? 0.4 : 0.9 }),
        );
        tire.rotation.x = Math.PI / 2;
        tire.position.set(x, 0.66, e * 1.2);
        s.root.add(tire);
      }
    }
  }
}

function drills(s: Structure, p: Plot) {
  const { box: b, use } = s;
  use("lawn");
  for (let i = 0; i < 10; i++) b(i * 4.1 - 18.45, 0.06, 0, 4.1, 0.15, 49, i % 2 ? 0x48602a : 0x546d32);
  use("paint");
  for (const end of [-1, 1]) {
    b(end * 19.5, 0.155, 0, 0.13, 0.025, 46, pale);
    b(0, 0.155, end * 23, 39, 0.025, 0.13, pale);
    b(end * 13, 0.155, -11, 0.13, 0.025, 16, pale);
    use("steel");
    for (let z = -24; z <= 24; z += 6) b(end * 21, 1.3, z, 0.11, 2.6, 0.11, steel);
    b(end * 21, 2.6, 0, 0.08, 0.08, 48, steel);
    use("paint");
  }
  b(0, 0.155, -3, 26, 0.025, 0.13, pale);
  b(0, 0.155, -19, 26, 0.025, 0.13, pale);
  if (p.row.level > 2) {
    for (let i = 0; i < 3; i++) {
      const z = 5 + i * 6;
      b(16, 0.59, z, 1.8, 0.16, 0.12, 0xffb12b);
      for (const x of [15.18, 16.82]) b(x, 0.36, z, 0.12, 0.52, 0.12, 0xffb12b);
    }
  }
  for (let i = 0; i < p.row.level + 2; i++) {
    const x = i * 4 - 12;
    b(x, 1, -7, 0.61, 1.7, 0.23, 0xf0c134);
    b(x, 1.99, -7, 0.4, 0.38, 0.25, 0xf0c134);
    for (const z of [5, 10, 15]) {
      b(x, 0.28, z, 0.55, 0.18, 0.55, 0xff7f23);
      b(x, 0.49, z, 0.24, 0.39, 0.24, 0xff7f23);
    }
  }
  for (const e of [-1, 1]) {
    b(e * 3.66, 1.34, -19, 0.15, 2.44, 0.15, pale);
    b(0, 2.56, e === 1 ? -19 : -21, 7.47, 0.15, 0.15, pale);
    b(e * 3.66, 2.56, -20, 0.15, 0.15, 2, pale);
    b(e * 18, 1.67, 2, 0.2, 3, 0.2, 0xe7b232);
  }
  for (let x = -3.66; x <= 3.66; x += 0.32) b(x, 1.34, -21, 0.032, 2.44, 0.032, pale);
  for (let y = 0.2; y < 2.55; y += 0.32) b(0, y, -21, 7.32, 0.032, 0.032, pale);
}

export function asset(s: Structure, p: Plot, plan: Plan) {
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
